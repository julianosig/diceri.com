//! Guests' voices (ADR 0019): recorded and reused like an account's, but kept in memory for
//! the visit, under clone names the media agent's orphan sweep removes. Signing up hands the
//! recording to the new account; otherwise it is forgotten with its clone.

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
    /// named like a call's (swept as orphans if the API forgets them in a restart).
    #[must_use]
    pub fn for_guests(&self) -> Self {
        Self {
            samples: self.guest_samples.clone(),
            guest_samples: None,
            account_prefix: format!("{}guest-", self.name_prefix),
            ..self.clone()
        }
    }

    /// A guest who signed up keeps their voice: the recording becomes the account's (kept
    /// encrypted, ADR 0015) and the account's clone is made from it at its next call; the
    /// guest's clone and recording are then forgotten.
    pub async fn hand_over(
        &self,
        guest: &AccountId,
        account: &AccountId,
    ) -> Result<(), VoiceError> {
        if let (Some((guest_samples, _)), Some((samples, clock))) =
            (&self.guest_samples, &self.samples)
            && let Some(sample) = guest_samples.find(guest).await?
        {
            samples.save(account, &sample, clock.now_ms()).await?;
        }
        self.forget_guest(guest).await
    }

    /// Deletes a guest's clone at the provider and drops their recording.
    pub async fn forget_guest(&self, guest: &AccountId) -> Result<(), VoiceError> {
        self.for_guests().delete_saved(guest).await.map(|_| ())
    }
}
