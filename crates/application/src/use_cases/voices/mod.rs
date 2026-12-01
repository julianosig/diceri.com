use std::sync::Arc;

use diceri_domain::{AccountId, Room, RoomCode, RoomId, RoomRuleError};

use crate::ports::{
    Clock, KeptClone, RoomChangeError, RoomRepository, RoomRepositoryError, SpeechToText,
    SpeechToTextError, VoiceCloneError, VoiceCloner, VoiceId, VoiceSample, VoiceSampleStore,
    VoiceSampleStoreError,
};

/// Every clone is named `diceri-<deployment>-…` so each deployment (prod, dev, e2e)
/// can find and delete its own orphans without touching the others' live clones.
#[must_use]
pub fn clone_name_prefix(deployment: &str) -> String {
    format!("diceri-{deployment}-")
}

/// Account clones are named `diceri-account-<deployment>-…`: outside the per-call prefix, so
/// the startup sweep of orphaned call clones never deletes them.
#[must_use]
pub fn account_clone_prefix(deployment: &str) -> String {
    format!("diceri-account-{deployment}-")
}

/// Guests' clones (ADR 0019) are `diceri-guest-<deployment>-…`: kept apart from both, and
/// all deleted when the API starts (guests do not outlive it).
#[must_use]
pub fn guest_clone_prefix(deployment: &str) -> String {
    format!("diceri-guest-{deployment}-")
}

/// Bounds on an uploaded sample: 5–15 s of 16 kHz mono 16-bit WAV is 160–480 KiB.
const MIN_SAMPLE_BYTES: usize = 8 * 1024;
const MAX_SAMPLE_BYTES: usize = 5 * 1024 * 1024;

#[derive(Debug, thiserror::Error)]
pub enum VoiceError {
    #[error("room not found")]
    NotFound,
    #[error("voice sample must be 16 kHz mono 16-bit WAV between 8 KiB and 5 MiB")]
    InvalidSample,
    /// The recording holds no clear speech (silence, noise, music): nothing is cloned.
    #[error("no clear speech in the recording")]
    NoSpeech,
    /// Speech could not be checked, so nothing is sent to the cloning provider.
    #[error(transparent)]
    SpeechCheck(#[from] SpeechToTextError),
    #[error(transparent)]
    Rule(#[from] RoomRuleError),
    #[error(transparent)]
    Clone(#[from] VoiceCloneError),
    #[error(transparent)]
    Repository(#[from] RoomRepositoryError),
    /// The account has no saved recording to clone again.
    #[error("no saved voice")]
    NoSavedVoice,
    #[error(transparent)]
    Samples(#[from] VoiceSampleStoreError),
    /// The operation's task stopped before finishing (a panic).
    #[error("voice operation stopped unexpectedly")]
    Interrupted,
}

impl From<RoomChangeError> for VoiceError {
    fn from(error: RoomChangeError) -> Self {
        match error {
            RoomChangeError::Rule(rule) => Self::Rule(rule),
            RoomChangeError::Repository(repository) => Self::Repository(repository),
        }
    }
}

/// Turns a few seconds of consented speech into a voice clone owned by the room. Only a
/// recording that is clearly someone speaking reaches the cloning provider.
#[derive(Clone)]
pub struct VoiceService {
    rooms: Arc<dyn RoomRepository>,
    cloner: Arc<dyn VoiceCloner>,
    recognizer: Arc<dyn SpeechToText>,
    name_prefix: String,
    /// Account clones (ADR 0017) are named apart, so the per-call orphan sweep leaves them.
    account_prefix: String,
    guest_prefix: String,
    /// Where each account's recording is kept (ADR 0015); `None`: not kept.
    samples: Option<(Arc<dyn VoiceSampleStore>, Arc<dyn Clock>)>,
    /// Where guests' recordings are kept for their visit (ADR 0019, in memory).
    guest_samples: Option<(Arc<dyn VoiceSampleStore>, Arc<dyn Clock>)>,
    /// One voice operation at a time per account: a recording finishing while "Delete my
    /// voice" runs (another tab) must not leave a clone nobody tracks.
    locks: Arc<AccountLocks>,
    /// Who may still record (a guest whose visit is on); `None`: anyone who reached here.
    allowed: Option<Allowed>,
}

impl std::fmt::Debug for VoiceService {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("VoiceService")
            .finish_non_exhaustive()
    }
}

impl VoiceService {
    #[must_use]
    pub fn new(
        rooms: Arc<dyn RoomRepository>,
        cloner: Arc<dyn VoiceCloner>,
        recognizer: Arc<dyn SpeechToText>,
        deployment: &str,
    ) -> Self {
        Self {
            rooms,
            cloner,
            recognizer,
            name_prefix: clone_name_prefix(deployment),
            account_prefix: account_clone_prefix(deployment),
            guest_prefix: guest_clone_prefix(deployment),
            samples: None,
            guest_samples: None,
            locks: Arc::default(),
            allowed: None,
        }
    }

    /// Keeps each account's recording in `samples` so it can be cloned again later.
    #[must_use]
    pub fn with_samples(
        mut self,
        samples: Arc<dyn VoiceSampleStore>,
        clock: Arc<dyn Clock>,
    ) -> Self {
        self.samples = Some((samples, clock));
        self
    }

    /// Keeps no recordings (no voice key configured): they are used for the call only.
    #[must_use]
    pub fn without_samples(mut self) -> Self {
        self.samples = None;
        self
    }

    /// Records `account`'s voice in this room: checks it is speech and clones it. With kept
    /// recordings (ADR 0015) the recording is kept and the clone becomes the account's, reused
    /// in later calls and replacing an older one (ADR 0017); otherwise it lasts the call.
    pub async fn record_for(
        &self,
        code: &RoomCode,
        account: &AccountId,
        sample: VoiceSample,
    ) -> Result<VoiceId, VoiceError> {
        let (this, account) = (self.clone(), *account);
        // Waiting for its turn, checking the recording and reading what the account has can
        // still be cut short; once the provider is asked for a clone, it always finishes
        // (kept or deleted, never lost).
        let turn = self.locks.lock(&account).await;
        self.ensure_allowed(&account)?;
        let checked = self.checked_room(code, &account, &sample).await?;
        let previous = match &self.samples {
            Some((samples, _)) => samples.kept_clone(&account).await?,
            None => None,
        };
        // That took a moment: the call may have ended or filled up meanwhile, and then the
        // recording never reaches the provider.
        let room = self.open_room_with_space(&checked.code, &account).await?;
        to_completion(async move {
            let _turn = turn;
            this.record_in(room, &account, sample, previous).await
        })
        .await
    }

    async fn record_in(
        &self,
        room: Room,
        account: &AccountId,
        sample: VoiceSample,
        previous: Option<KeptClone>,
    ) -> Result<VoiceId, VoiceError> {
        let Some((samples, clock)) = &self.samples else {
            let voice = self.cloner.create(&self.call_name(&room), sample).await?;
            // A call's clone that cannot join the room (it ended meanwhile) would be orphaned.
            self.adopt(room.id, account, &voice).await?;
            return Ok(voice);
        };
        let voice = self
            .cloner
            .create(&self.account_name(account), sample.clone())
            .await?;
        // If the call ended or filled up meanwhile, or the clone cannot be stored, the new
        // clone goes and the account keeps the voice it had: the old one goes only after.
        self.adopt(room.id, account, &voice).await?;
        if let Err(error) = samples.save(account, &sample, clock.now_ms()).await {
            warn_not_kept(&error, account);
        }
        if let Some(old) = previous.filter(|old| self.is_ours(old) && old.voice != voice) {
            self.discard(&old.voice);
        }
        Ok(voice)
    }

    /// The account's voice for this room: its kept clone when the provider holds one
    /// (instant), otherwise a clone made once from the kept recording and kept from then on.
    pub async fn clone_saved(
        &self,
        code: &RoomCode,
        account: &AccountId,
    ) -> Result<VoiceId, VoiceError> {
        let (samples, _) = self.samples.as_ref().ok_or(VoiceError::NoSavedVoice)?;
        let (this, account) = (self.clone(), *account);
        // Everything before the provider call can still be cut short.
        let turn = self.locks.lock(&account).await;
        self.ensure_allowed(&account)?;
        if let Some(kept) = samples
            .kept_clone(&account)
            .await?
            .filter(|kept| self.is_ours(kept))
        {
            let room = self.find_room(code).await?;
            self.register(room.id, &account, &kept.voice).await?;
            return Ok(kept.voice);
        }
        let sample = samples
            .find(&account)
            .await?
            .ok_or(VoiceError::NoSavedVoice)?;
        // Looked at last, just before the provider is asked for a clone.
        let room = self.open_room_with_space(code, &account).await?;
        to_completion(async move {
            let _turn = turn;
            this.clone_kept(room, &account, sample).await
        })
        .await
    }

    /// Clones the kept recording, then registers and keeps the clone (deleted if it cannot).
    async fn clone_kept(
        &self,
        room: Room,
        account: &AccountId,
        sample: VoiceSample,
    ) -> Result<VoiceId, VoiceError> {
        let voice = self
            .cloner
            .create(&self.account_name(account), sample)
            .await?;
        self.adopt(room.id, account, &voice).await?;
        Ok(voice)
    }

    /// Registers a new clone in the room and stores it as the account's (with kept
    /// recordings); if either fails it is deleted, never left untracked at the provider.
    async fn adopt(
        &self,
        room: RoomId,
        account: &AccountId,
        voice: &VoiceId,
    ) -> Result<(), VoiceError> {
        // The voice this replaces in the room, put back if the new one cannot be kept.
        let previous = self
            .rooms
            .find_by_id(&room)
            .await?
            .and_then(|stored| stored.voice_of(account).map(str::to_owned));
        self.register(room, account, voice)
            .await
            .inspect_err(|_| self.discard(voice))?;
        if let Err(error) = self.keep(account, voice).await {
            // Not kept: it leaves the room and the voice it replaced comes back.
            let (account, voice_id) = (*account, voice.0.clone());
            let take_back = move |room: &mut Room| {
                room.unregister_voice(&account, &voice_id);
                match previous {
                    Some(previous) => room.register_voice(account, previous),
                    None => Ok(()),
                }
            };
            let _ = self.rooms.modify(&room, Box::new(take_back)).await;
            self.discard(voice);
            return Err(error);
        }
        Ok(())
    }

    /// Whether `account` has a kept recording.
    pub async fn has_saved(&self, account: &AccountId) -> Result<bool, VoiceError> {
        match &self.samples {
            Some((samples, _)) => Ok(samples.has(account).await?),
            None => Ok(false),
        }
    }

    /// "Delete my voice": the account's clone at the provider, then the kept recording;
    /// `false` when there was no recording.
    pub async fn delete_saved(&self, account: &AccountId) -> Result<bool, VoiceError> {
        let (this, account) = (self.clone(), *account);
        let turn = self.locks.lock(&account).await;
        to_completion(async move {
            let _turn = turn;
            this.forget_saved(&account).await
        })
        .await
    }

    async fn forget_saved(&self, account: &AccountId) -> Result<bool, VoiceError> {
        let Some((samples, _)) = &self.samples else {
            return Ok(false);
        };
        // The provider first: if it fails, nothing is deleted and the person can try again,
        // instead of losing the only reference to a clone that still exists.
        if let Some(kept) = samples
            .kept_clone(account)
            .await?
            .filter(|kept| self.is_ours(kept))
        {
            self.cloner.delete(&kept.voice).await?;
        }
        Ok(samples.delete(account).await?)
    }

    /// Registers `voice` in the room as `account`'s, on the room as it is now: cloning takes
    /// seconds, and a copy read before it would undo what happened meanwhile (the host ending
    /// the call, a guest let in). Rejoining (a reload) reuses the clone: registered once.
    async fn register(
        &self,
        room: RoomId,
        account: &AccountId,
        voice: &VoiceId,
    ) -> Result<(), VoiceError> {
        let (account, voice_id) = (*account, voice.0.clone());
        let change = move |room: &mut Room| {
            room.ensure_open()?;
            if room.has_voice_of(&account, &voice_id) {
                return Ok(());
            }
            room.register_voice(account, voice_id)
        };
        self.rooms.modify(&room, Box::new(change)).await?;
        Ok(())
    }

    /// Named by the room id: the provider never sees the room's link code.
    fn call_name(&self, room: &Room) -> String {
        format!("{}{}", self.name_prefix, room.id)
    }

    fn account_name(&self, account: &AccountId) -> String {
        format!("{}{}", self.account_prefix, account)
    }

    /// Clones held by another provider cannot be used (or deleted) through this one.
    fn is_ours(&self, kept: &KeptClone) -> bool {
        kept.provider == self.cloner.provider()
    }

    /// Stores `voice` as the account's clone (ADR 0017).
    async fn keep(&self, account: &AccountId, voice: &VoiceId) -> Result<(), VoiceError> {
        let Some((samples, clock)) = &self.samples else {
            return Ok(());
        };
        let kept = KeptClone {
            provider: self.cloner.provider().to_owned(),
            voice: voice.clone(),
        };
        Ok(samples.keep_clone(account, &kept, clock.now_ms()).await?)
    }

    /// Deletes a clone nobody will track (its call ended meanwhile, or a newer recording
    /// replaced it), trying a few times, on its own task: a request cut short by its time
    /// limit must not stop the cleanup. Once this gives up, only the logged id finds it.
    fn discard(&self, voice: &VoiceId) {
        let (cloner, voice) = (self.cloner.clone(), voice.clone());
        tokio::spawn(async move { discard_with_retries(cloner.as_ref(), &voice).await });
    }
}

fn warn_not_kept(error: &VoiceSampleStoreError, account: &AccountId) {
    tracing::warn!(%error, account_id = %account, "voice recording not kept");
}

mod checks;
mod guests;
mod lifecycle;
mod names;

pub use names::is_usable_deployment;

use guests::Allowed;
use lifecycle::{AccountLocks, discard_with_retries, to_completion};

#[cfg(test)]
mod failure_tests;
#[cfg(test)]
mod tests;
