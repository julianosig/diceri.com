//! Guests (ADR 0019): someone joining another person's room without an account. A guest is
//! an id and a secret key, kept in memory only, for a visit of at most `GUEST_TTL_MS`. At
//! the end they sign up (their voice goes to the account) or are forgotten with their voice.

use std::collections::HashMap;
use std::sync::{Arc, Mutex, PoisonError};

use diceri_domain::{AccessKey, AccountId};

use super::{VoiceError, VoiceService};
use crate::ports::{Clock, IdGenerator, RandomSource};

/// How long a visit lasts at most: longer than any call a plan allows.
pub const GUEST_TTL_MS: u64 = 6 * 60 * 60 * 1000;
/// Guests at once: bounds the memory (and voices) that visitors without an account can take.
pub const MAX_GUESTS: usize = 1_000;

#[derive(Debug, PartialEq, Eq, thiserror::Error)]
pub enum GuestError {
    #[error("too many guests right now; try again in a few minutes")]
    Full,
}

struct Guest {
    key: AccessKey,
    started_at_ms: u64,
}

#[derive(Clone)]
pub struct GuestService {
    guests: Arc<Mutex<HashMap<AccountId, Guest>>>,
    ids: Arc<dyn IdGenerator>,
    random: Arc<dyn RandomSource>,
    clock: Arc<dyn Clock>,
    /// Their voices, forgotten or handed over with them; `None` without voice cloning.
    voices: Option<VoiceService>,
}

impl std::fmt::Debug for GuestService {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("GuestService")
            .finish_non_exhaustive()
    }
}

impl GuestService {
    #[must_use]
    pub fn new(
        ids: Arc<dyn IdGenerator>,
        random: Arc<dyn RandomSource>,
        clock: Arc<dyn Clock>,
        voices: Option<VoiceService>,
    ) -> Self {
        Self {
            guests: Arc::default(),
            ids,
            random,
            clock,
            voices,
        }
    }

    /// A new guest: their id and the key that proves it (returned once, never kept readable
    /// anywhere but the guest's cookie).
    pub fn start(&self) -> Result<(AccountId, AccessKey), GuestError> {
        let now = self.clock.now_ms();
        let mut guests = self.lock();
        if guests.len() >= MAX_GUESTS {
            return Err(GuestError::Full);
        }
        let (id, key) = (
            self.ids.account_id(),
            AccessKey::from_random_bytes(self.random.random_128()),
        );
        let guest = Guest {
            key: key.clone(),
            started_at_ms: now,
        };
        guests.insert(id, guest);
        Ok((id, key))
    }

    /// The guest `key` belongs to, while their visit lasts. Every key is compared (in
    /// constant time), so the answer's timing tells nothing about which keys exist.
    #[must_use]
    pub fn authenticate(&self, key: &AccessKey) -> Option<AccountId> {
        let now = self.clock.now_ms();
        let guests = self.lock();
        let mut found = None;
        for (id, guest) in guests.iter() {
            if guest.key == *key && !expired(guest, now) {
                found = Some(*id);
            }
        }
        found
    }

    /// The guest signed up as `account`: their voice becomes the account's, and they end.
    pub async fn hand_over(
        &self,
        guest: &AccountId,
        account: &AccountId,
    ) -> Result<(), VoiceError> {
        self.lock().remove(guest);
        match &self.voices {
            Some(voices) => voices.hand_over(guest, account).await,
            None => Ok(()),
        }
    }

    /// The guest declined to sign up (or their visit ran out): they end with their voice.
    pub async fn forget(&self, guest: &AccountId) -> Result<(), VoiceError> {
        self.lock().remove(guest);
        match &self.voices {
            Some(voices) => voices.forget_guest(guest).await,
            None => Ok(()),
        }
    }

    /// Ends every visit that ran out (called once a minute).
    pub async fn sweep(&self) {
        let now = self.clock.now_ms();
        let ended: Vec<AccountId> = self
            .lock()
            .iter()
            .filter(|(_, guest)| expired(guest, now))
            .map(|(id, _)| *id)
            .collect();
        for guest in ended {
            if let Err(error) = self.forget(&guest).await {
                tracing::warn!(%error, guest_id = %guest, "guest's voice not deleted");
            }
        }
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, HashMap<AccountId, Guest>> {
        self.guests.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

fn expired(guest: &Guest, now_ms: u64) -> bool {
    now_ms.saturating_sub(guest.started_at_ms) >= GUEST_TTL_MS
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::{AtomicU64, Ordering};

    use super::*;
    use crate::test_support::{CountingRandom, FakeClock, SequentialIds};

    fn guests() -> (GuestService, Arc<FakeClock>) {
        let clock = Arc::new(FakeClock(AtomicU64::new(1_000)));
        let service = GuestService::new(
            Arc::new(SequentialIds::default()),
            Arc::new(CountingRandom::default()),
            clock.clone(),
            None,
        );
        (service, clock)
    }

    #[tokio::test]
    async fn a_guest_is_known_by_their_key_until_their_visit_ends() {
        let (guests, clock) = guests();
        let (id, key) = guests.start().unwrap();
        let (other, _) = guests.start().unwrap();
        assert_ne!(id, other);
        assert_eq!(guests.authenticate(&key), Some(id));
        clock.0.fetch_add(GUEST_TTL_MS, Ordering::Relaxed);
        assert_eq!(guests.authenticate(&key), None);
        guests.sweep().await;
        assert!(guests.lock().is_empty());
    }

    #[tokio::test]
    async fn a_guest_who_declines_or_signs_up_is_gone() {
        let (guests, _) = guests();
        let (declined, declined_key) = guests.start().unwrap();
        let (signed_up, signed_up_key) = guests.start().unwrap();
        guests.forget(&declined).await.unwrap();
        let account = AccountId::from_parts(1, [1; 10]);
        guests.hand_over(&signed_up, &account).await.unwrap();
        assert_eq!(guests.authenticate(&declined_key), None);
        assert_eq!(guests.authenticate(&signed_up_key), None);
    }

    #[test]
    fn only_so_many_guests_at_once() {
        let (guests, _) = guests();
        for _ in 0..MAX_GUESTS {
            guests.start().unwrap();
        }
        assert_eq!(guests.start().unwrap_err(), GuestError::Full);
    }
}
