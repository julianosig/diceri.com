//! Guests' voices (ADR 0019): recorded and reused like an account's, but kept in memory for
//! the visit, under clone names of their own. Signing up hands the recording to the new
//! account; otherwise it is forgotten with its clone.

use std::sync::Arc;

use diceri_domain::{AccountId, Room};

use super::{VoiceError, VoiceService};
use crate::ports::{Clock, VoiceSampleStore};

impl VoiceService {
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
    /// named apart (see `guest_clone_prefix`).
    #[must_use]
    pub fn for_guests(&self) -> Self {
        Self {
            samples: self.guest_samples.clone(),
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

    /// Deletes a guest's clone at the provider, drops their recording, and takes their voice
    /// and waiting requests out of the rooms still open (their places are free again).
    pub async fn forget_guest(&self, guest: &AccountId) -> Result<(), VoiceError> {
        self.for_guests().delete_saved(guest).await?;
        let guest = *guest;
        for room in self.rooms.live_rooms().await? {
            let voice = room.voice_of(&guest).map(str::to_owned);
            let waiting = room.pending().any(|request| request.account == guest);
            if voice.is_none() && !waiting {
                continue;
            }
            let leave = move |room: &mut Room| {
                if let Some(voice) = &voice {
                    room.unregister_voice(&guest, voice);
                }
                room.withdraw_requests_of(&guest);
                Ok(())
            };
            self.rooms.modify(&room.id, Box::new(leave)).await?;
        }
        Ok(())
    }

    /// Deletes every guest clone at the provider: called when the API starts, since guests
    /// do not outlive it.
    pub async fn delete_guest_clones(&self) -> Result<usize, VoiceError> {
        Ok(self.cloner.delete_all_named(&self.guest_prefix).await?)
    }
}
