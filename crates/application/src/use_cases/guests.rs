//! Guests (ADR 0019): someone joining another person's room without an account. A guest is
//! an id and a secret key, kept in memory only, for a visit of at least `GUEST_TTL_MS`
//! (longer while they are in calls). At the end they sign up (their voice goes to the
//! account) or are forgotten with their voice.

use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use diceri_domain::{AccessKey, AccountId, NetworkId};
use futures_util::future::join_all;

use super::{VoiceError, VoiceService};
use crate::ports::{Clock, IdGenerator, RandomSource};

/// How long a visit lasts at least.
pub const GUEST_TTL_MS: u64 = 6 * 60 * 60 * 1000;
/// A guest given call credentials keeps their visit at least this long after: longer than
/// any call a plan allows, so a visit never ends (with its voice) during a call.
const IN_CALL_MS: u64 = 3 * 60 * 60 * 1000;
/// Guests at once, in all: bounds the memory visitors without an account can take.
pub const MAX_GUESTS: usize = 10_000;
/// Guests at once from one network (when networks are known): one network cannot take the
/// places of everyone else, or fill a room's voices and requests alone.
pub const MAX_GUESTS_PER_NETWORK: usize = 5;

#[derive(Debug, PartialEq, Eq, thiserror::Error)]
pub enum GuestError {
    #[error("too many guests right now; try again in a few minutes")]
    Full,
    #[error("too many guests from this network right now")]
    NetworkFull,
}

struct Guest {
    key: AccessKey,
    network: Option<NetworkId>,
    started_at_ms: u64,
    /// When they were last given call credentials (Unix ms).
    in_call_at_ms: u64,
}

/// A visit that ended: remembered for a visit's length, so its call credentials stop
/// working, and until its voice is deleted (retried each minute when that fails).
struct Ended {
    at_ms: u64,
    voice_left: bool,
}

#[derive(Default)]
struct Visits {
    live: HashMap<AccountId, Guest>,
    ended: HashMap<AccountId, Ended>,
}

#[derive(Clone)]
pub struct GuestService {
    visits: Arc<Mutex<Visits>>,
    sweeping: Arc<AtomicBool>,
    ids: Arc<dyn IdGenerator>,
    random: Arc<dyn RandomSource>,
    clock: Arc<dyn Clock>,
    /// Their voices, deleted or handed over when visits end; `None` without voice cloning.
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
            visits: Arc::default(),
            sweeping: Arc::default(),
            ids,
            random,
            clock,
            voices,
        }
    }

    /// A new guest from `network` (`None` when networks are not told apart): their id and
    /// the key that proves it, returned once for the guest's cookie.
    pub fn start(&self, network: Option<NetworkId>) -> Result<(AccountId, AccessKey), GuestError> {
        let now = self.clock.now_ms();
        let mut visits = self.lock();
        if visits.live.len() >= MAX_GUESTS {
            return Err(GuestError::Full);
        }
        if let Some(network) = network {
            let from_network = visits
                .live
                .values()
                .filter(|guest| guest.network == Some(network))
                .count();
            if from_network >= MAX_GUESTS_PER_NETWORK {
                return Err(GuestError::NetworkFull);
            }
        }
        let id = self.ids.account_id();
        let key = AccessKey::from_random_bytes(self.random.random_128());
        let guest = Guest {
            key: key.clone(),
            network,
            started_at_ms: now,
            in_call_at_ms: 0,
        };
        visits.live.insert(id, guest);
        Ok((id, key))
    }

    /// The guest `key` belongs to, while their visit lasts. Every key is compared (in
    /// constant time), so the answer's timing tells nothing about which keys exist.
    #[must_use]
    pub fn authenticate(&self, key: &AccessKey) -> Option<AccountId> {
        let now = self.clock.now_ms();
        let mut found = None;
        for (id, guest) in &self.lock().live {
            if guest.key == *key && !expired(guest, now) {
                found = Some(*id);
            }
        }
        found
    }

    /// Whether `guest`'s visit is still on.
    #[must_use]
    pub fn is_live(&self, guest: &AccountId) -> bool {
        self.lock().live.contains_key(guest)
    }

    /// Whether `id` was a guest whose visit ended: their call credentials stop working.
    #[must_use]
    pub fn has_ended(&self, id: &AccountId) -> bool {
        self.lock().ended.contains_key(id)
    }

    /// `guest` was given call credentials: their visit lasts at least the length of a call.
    pub fn in_call(&self, guest: &AccountId) {
        let now = self.clock.now_ms();
        if let Some(visit) = self.lock().live.get_mut(guest) {
            visit.in_call_at_ms = now;
        }
    }

    /// The guest signed up as `account`: their recording becomes the account's, and the
    /// visit ends.
    pub async fn hand_over(
        &self,
        guest: &AccountId,
        account: &AccountId,
    ) -> Result<(), VoiceError> {
        self.end(guest);
        let Some(voices) = &self.voices else {
            return Ok(());
        };
        // The recording first: deleting the guest's voice drops it.
        let handed = voices.hand_over(guest, account).await;
        let cleaned = self.clean_voice(guest).await;
        handed.and(cleaned)
    }

    /// The guest declined to sign up (or signed in to an account they had): the visit ends
    /// and their voice is deleted.
    pub async fn forget(&self, guest: &AccountId) -> Result<(), VoiceError> {
        self.end(guest);
        self.clean_voice(guest).await
    }

    /// Once a minute: ends visits that ran out, deletes the voices of ended visits (again,
    /// when an earlier try failed), and forgets visits ended long enough ago. Runs at most
    /// once at a time; the deletions run together.
    pub async fn sweep(&self) {
        if self.sweeping.swap(true, Ordering::AcqRel) {
            return;
        }
        let now = self.clock.now_ms();
        let expired_now: Vec<AccountId> = self
            .lock()
            .live
            .iter()
            .filter(|(_, guest)| expired(guest, now))
            .map(|(id, _)| *id)
            .collect();
        for guest in &expired_now {
            self.end(guest);
        }
        let left: Vec<AccountId> = {
            let mut visits = self.lock();
            visits.ended.retain(|_, ended| {
                ended.voice_left || now.saturating_sub(ended.at_ms) < GUEST_TTL_MS
            });
            visits
                .ended
                .iter()
                .filter(|(_, ended)| ended.voice_left)
                .map(|(id, _)| *id)
                .collect()
        };
        for (guest, cleaned) in left
            .iter()
            .zip(join_all(left.iter().map(|g| self.clean_voice(g))).await)
        {
            if let Err(error) = cleaned {
                tracing::warn!(%error, guest_id = %guest, "guest's voice not deleted yet");
            }
        }
        self.sweeping.store(false, Ordering::Release);
    }

    /// The visit stops authenticating at once; its voice is still to be deleted.
    fn end(&self, guest: &AccountId) {
        let now = self.clock.now_ms();
        let mut visits = self.lock();
        visits.live.remove(guest);
        visits.ended.insert(
            *guest,
            Ended {
                at_ms: now,
                voice_left: true,
            },
        );
    }

    /// Deletes `guest`'s voice; on failure it stays marked for the next sweep.
    async fn clean_voice(&self, guest: &AccountId) -> Result<(), VoiceError> {
        if let Some(voices) = &self.voices {
            voices.forget_guest(guest).await?;
        }
        if let Some(ended) = self.lock().ended.get_mut(guest) {
            ended.voice_left = false;
        }
        Ok(())
    }

    fn lock(&self) -> MutexGuard<'_, Visits> {
        self.visits.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

fn expired(guest: &Guest, now_ms: u64) -> bool {
    now_ms.saturating_sub(guest.started_at_ms) >= GUEST_TTL_MS
        && now_ms.saturating_sub(guest.in_call_at_ms) >= IN_CALL_MS
}

#[cfg(test)]
#[path = "guests_tests.rs"]
mod tests;
