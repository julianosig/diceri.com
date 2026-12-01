//! Guests' voices (ADR 0019): recorded and reused like an account's, but kept in memory for
//! the visit, under clone names of their own. Signing up hands the recording to the new
//! account; otherwise it is forgotten with its clone.

use std::collections::HashSet;
use std::sync::Arc;

use diceri_domain::AccountId;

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

    /// Deletes a guest's clone at the provider and drops their recording.
    pub async fn forget_guest(&self, guest: &AccountId) -> Result<(), VoiceError> {
        self.for_guests().delete_saved(guest).await.map(|_| ())
    }

    /// Deletes every guest clone at the provider whose guest is not in `known` (left by a
    /// restart, or by a deletion that failed); returns how many went.
    pub async fn delete_guest_clones_except(
        &self,
        known: &HashSet<AccountId>,
    ) -> Result<usize, VoiceError> {
        let listed = self.cloner.list_named(&self.guest_prefix).await?;
        let mut deleted = 0;
        for clone in listed {
            let owner = clone.name[self.guest_prefix.len()..]
                .parse::<AccountId>()
                .ok();
            if owner.is_some_and(|owner| known.contains(&owner)) {
                continue;
            }
            self.cloner.delete(&clone.voice).await?;
            deleted += 1;
        }
        Ok(deleted)
    }
}
