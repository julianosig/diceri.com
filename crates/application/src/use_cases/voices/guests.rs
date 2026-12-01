//! Guests' voices (ADR 0019): recorded and reused like an account's, but kept in memory for
//! the visit, under clone names of their own. Signing up hands the recording to the new
//! account; otherwise it is forgotten with its clone.

use std::sync::Arc;

use diceri_domain::AccountId;

use super::{VoiceError, VoiceService};
use crate::ports::{Clock, VoiceId, VoiceSampleStore};

/// Whether someone may still record (checked once their turn comes).
pub(super) type Allowed = Arc<dyn Fn(&AccountId) -> bool + Send + Sync>;

impl VoiceService {
    /// Records only for those `allowed` still says may, checked once their turn comes: a
    /// guest whose visit ended while waiting gets no clone.
    #[must_use]
    pub fn only_while(
        mut self,
        allowed: impl Fn(&AccountId) -> bool + Send + Sync + 'static,
    ) -> Self {
        self.allowed = Some(Arc::new(allowed));
        self
    }

    pub(super) fn ensure_allowed(&self, account: &AccountId) -> Result<(), VoiceError> {
        match &self.allowed {
            Some(allowed) if !allowed(account) => Err(VoiceError::NotFound),
            _ => Ok(()),
        }
    }

    /// Keeps guests' recordings in `store` (in memory) while their visit lasts.
    #[must_use]
    pub fn with_guest_samples(
        mut self,
        store: Arc<dyn VoiceSampleStore>,
        clock: Arc<dyn Clock>,
    ) -> Self {
        self.guest_samples = Some((store, clock));
        self
    }

    /// This service as used for guests: their recordings in the guest store, their clones
    /// named apart (see `guest_clone_prefix`). Where accounts' recordings are not kept
    /// either (no voice key), a guest's voice lasts the call, as everyone's does.
    #[must_use]
    pub fn for_guests(&self) -> Self {
        let samples = self.samples.as_ref().and(self.guest_samples.clone());
        Self {
            samples,
            guest_samples: None,
            account_prefix: self.guest_prefix.clone(),
            ..self.clone()
        }
    }

    /// A guest who signed up keeps their voice: their recording becomes the account's (kept
    /// encrypted, ADR 0015), and the account's clone is made from it at its next call. The
    /// guest's own clone and recording are deleted afterwards (`forget_guest`).
    pub async fn hand_over(
        &self,
        guest: &AccountId,
        account: &AccountId,
    ) -> Result<(), VoiceError> {
        // After any recording of the guest or of the account still finishing; a recording
        // the account already has (made from another tab meanwhile) is kept.
        let _guest_turn = self.locks.lock(guest).await;
        let _account_turn = self.locks.lock(account).await;
        if let (Some((guest_samples, _)), Some((samples, clock))) =
            (&self.guest_samples, &self.samples)
            && !samples.has(account).await?
            && let Some(sample) = guest_samples.find(guest).await?
        {
            samples.save(account, &sample, clock.now_ms()).await?;
        }
        Ok(())
    }

    /// The size of the recording kept for `guest` now (0 when none).
    pub async fn guest_sample_bytes(&self, guest: &AccountId) -> Result<usize, VoiceError> {
        let Some((store, _)) = &self.guest_samples else {
            return Ok(0);
        };
        Ok(store
            .find(guest)
            .await?
            .map_or(0, |sample| sample.bytes.len()))
    }

    /// Deletes a guest's clone at the provider and drops their recording.
    pub async fn forget_guest(&self, guest: &AccountId) -> Result<(), VoiceError> {
        self.for_guests().delete_saved(guest).await.map(|_| ())
    }

    /// Every guest clone of this deployment at the provider, with its guest. A name that
    /// is not this prefix and a guest id (another deployment named with this one's prefix,
    /// such as `prod-canary` for `prod`) is not ours and left out.
    pub async fn guest_clones(&self) -> Result<Vec<(AccountId, VoiceId)>, VoiceError> {
        let listed = self.cloner.list_named(&self.guest_prefix).await?;
        let prefix = self.guest_prefix.len();
        Ok(listed
            .into_iter()
            .filter_map(|clone| Some((clone.name.get(prefix..)?.parse().ok()?, clone.voice)))
            .collect())
    }

    /// Deletes one clone at the provider.
    pub async fn delete_clone(&self, voice: &VoiceId) -> Result<(), VoiceError> {
        Ok(self.cloner.delete(voice).await?)
    }
}
