//! Guests (ADR 0019): someone joining another person's room without an account. A guest is
//! an id and a secret key, kept in memory only, for a visit of at least `GUEST_TTL_MS`
//! (longer while they are in calls). When a visit ends (sign-up, sign-in, "no thanks", time)
//! it stops at once; what it leaves behind is cleaned up apart (`cleanup.rs`).

use std::collections::{HashMap, HashSet, VecDeque};
use std::sync::atomic::AtomicBool;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use diceri_domain::{AccessKey, AccountId, NetworkId};

use super::VoiceService;
use crate::ports::{Clock, IdGenerator, RandomSource, RoomRepository};

/// How long a visit lasts at least.
pub const GUEST_TTL_MS: u64 = 6 * 60 * 60 * 1000;
/// A guest given call credentials keeps their visit at least this long after: longer than
/// any call a plan allows (checked when plans are configured), so a visit never ends (with
/// its voice) during a call.
pub const GUEST_CALL_MS: u64 = 3 * 60 * 60 * 1000;
/// Guests at once, visiting or being cleaned up: bounds what visitors can take in memory.
pub const MAX_GUESTS: usize = 10_000;
/// Guests at once from one network: one network cannot take the places of everyone else,
/// while an office or school behind one address still brings a class of visitors.
pub const MAX_GUESTS_PER_NETWORK: usize = 20;
/// Voices a guest may record in one visit: each costs speech recognition and a clone.
pub const MAX_RECORDINGS_PER_VISIT: u32 = 5;
/// Voices one network's guests may record in an hour, whatever visits they start.
pub const MAX_RECORDINGS_PER_NETWORK_HOUR: usize = 30;
/// Guests' recordings held in memory at once, in all.
pub const MAX_GUEST_AUDIO_BYTES: usize = 512 * 1024 * 1024;
const HOUR_MS: u64 = 60 * 60 * 1000;

#[derive(Debug, PartialEq, Eq, thiserror::Error)]
pub enum GuestError {
    #[error("too many guests right now; try again in a few minutes")]
    Full,
    #[error("too many guests from this network right now")]
    NetworkFull,
    #[error("too many recordings; try again later")]
    TooManyRecordings,
}

struct Guest {
    key: AccessKey,
    network: Option<NetworkId>,
    started_at_ms: u64,
    /// When they were last given call credentials (Unix ms).
    in_call_at_ms: u64,
    recordings: u32,
    /// Size of the latest recording, kept in memory until the visit is cleaned up.
    audio_bytes: usize,
    /// Uploads under way, reserved until they are kept or refused (or the visit ends).
    reserved_bytes: usize,
    /// Whether they recorded or asked to join: only then may rooms hold anything of theirs.
    in_rooms: bool,
}

impl Guest {
    /// What is left of this visit once it ends.
    fn ended(&self, leftover: Leftover) -> Ending {
        Ending {
            leftover,
            network: self.network,
            audio_bytes: self.audio_bytes + self.reserved_bytes,
            in_rooms: self.in_rooms,
        }
    }
}

/// What an ended visit still needs done.
#[derive(Clone, Copy)]
enum Leftover {
    /// Delete its voice (and its place in rooms).
    Forget,
    /// Give its recording to the account it signed up as, then forget it.
    HandOver(AccountId),
}

struct Ending {
    leftover: Leftover,
    network: Option<NetworkId>,
    audio_bytes: usize,
    in_rooms: bool,
}

#[derive(Default)]
struct Visits {
    live: HashMap<AccountId, Guest>,
    /// Ended visits whose leftovers are not cleaned up yet.
    ending: HashMap<AccountId, Ending>,
    /// When each network's guests recorded in the last hour.
    recorded: HashMap<NetworkId, VecDeque<u64>>,
    /// Visits being cleaned up right now: one cleanup at a time each.
    cleaning: HashSet<AccountId>,
}

#[derive(Clone)]
pub struct GuestService {
    visits: Arc<Mutex<Visits>>,
    sweeping: Arc<AtomicBool>,
    last_reconciled_ms: Arc<Mutex<u64>>,
    ids: Arc<dyn IdGenerator>,
    random: Arc<dyn RandomSource>,
    clock: Arc<dyn Clock>,
    rooms: Arc<dyn RoomRepository>,
    /// Their voices; `None` without voice cloning.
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
        rooms: Arc<dyn RoomRepository>,
        voices: Option<VoiceService>,
    ) -> Self {
        Self {
            visits: Arc::default(),
            sweeping: Arc::default(),
            last_reconciled_ms: Arc::default(),
            ids,
            random,
            clock,
            rooms,
            voices,
        }
    }

    /// A new guest from `network` (`None` when networks are not told apart): their id and
    /// the key that proves it, returned once for the guest's cookie.
    pub fn start(&self, network: Option<NetworkId>) -> Result<(AccountId, AccessKey), GuestError> {
        let now = self.clock.now_ms();
        let mut visits = self.lock();
        if visits.live.len() + visits.ending.len() >= MAX_GUESTS {
            return Err(GuestError::Full);
        }
        if network.is_some() && visits.count_from(network) >= MAX_GUESTS_PER_NETWORK {
            return Err(GuestError::NetworkFull);
        }
        let id = self.ids.account_id();
        let key = AccessKey::from_random_bytes(self.random.random_128());
        let guest = Guest {
            key: key.clone(),
            network,
            started_at_ms: now,
            in_call_at_ms: 0,
            recordings: 0,
            audio_bytes: 0,
            reserved_bytes: 0,
            in_rooms: false,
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

    /// The other guests visiting from `guest`'s network (none when it is not known).
    #[must_use]
    pub fn network_peers(&self, guest: &AccountId) -> Vec<AccountId> {
        let visits = self.lock();
        let Some(network) = visits.live.get(guest).and_then(|visit| visit.network) else {
            return Vec::new();
        };
        visits
            .live
            .iter()
            .filter(|(id, visit)| *id != guest && visit.network == Some(network))
            .map(|(id, _)| *id)
            .collect()
    }

    /// Whether `guest`'s visit is still on.
    #[must_use]
    pub fn is_live(&self, guest: &AccountId) -> bool {
        let now = self.clock.now_ms();
        self.lock()
            .live
            .get(guest)
            .is_some_and(|visit| !expired(visit, now))
    }

    /// Whether `id` may be given call credentials: not a guest whose visit is over. Anyone
    /// who is not a guest may. Changes nothing (see `admit_to_call`).
    #[must_use]
    pub fn may_join_call(&self, id: &AccountId) -> bool {
        let now = self.clock.now_ms();
        let visits = self.lock();
        !visits.ending.contains_key(id)
            && visits.live.get(id).is_none_or(|visit| !expired(visit, now))
    }

    /// `id` is being given call credentials: refused (`false`) for a guest whose visit is
    /// over; a guest still visiting keeps it for the length of a call. Called only once the
    /// credentials exist, so a refused attempt never prolongs a visit.
    #[must_use]
    pub fn admit_to_call(&self, id: &AccountId) -> bool {
        let now = self.clock.now_ms();
        let mut visits = self.lock();
        if visits.ending.contains_key(id) {
            return false;
        }
        match visits.live.get_mut(id) {
            Some(visit) if expired(visit, now) => false,
            Some(visit) => {
                visit.in_call_at_ms = now;
                true
            }
            None => true,
        }
    }

    /// The voice service for guests: their recordings kept for the visit, and only while it
    /// lasts (one ending meanwhile records nothing).
    #[must_use]
    pub fn voices(&self) -> Option<VoiceService> {
        let this = self.clone();
        let voices = self.voices.as_ref()?.for_guests();
        Some(voices.only_while(move |guest| this.is_live(guest)))
    }

    /// `guest` is about to record a voice of `bytes`: refused past `MAX_RECORDINGS_PER_VISIT`,
    /// past `MAX_RECORDINGS_PER_NETWORK_HOUR` for their network, or when guests' recordings
    /// would take more than `MAX_GUEST_AUDIO_BYTES` of memory (charged once kept: `recorded`).
    pub fn note_recording(&self, guest: &AccountId, bytes: usize) -> Result<(), GuestError> {
        let now = self.clock.now_ms();
        let mut visits = self.lock();
        // Reserved at once, so uploads side by side never all fit in the same space.
        if visits.audio_bytes().saturating_add(bytes) > MAX_GUEST_AUDIO_BYTES {
            return Err(GuestError::Full);
        }
        let visit = visits
            .live
            .get(guest)
            .ok_or(GuestError::TooManyRecordings)?;
        let network = visit.network;
        if visit.recordings >= MAX_RECORDINGS_PER_VISIT {
            return Err(GuestError::TooManyRecordings);
        }
        if let Some(network) = network {
            let times = visits.recorded.entry(network).or_default();
            while times
                .front()
                .is_some_and(|at| now.saturating_sub(*at) >= HOUR_MS)
            {
                times.pop_front();
            }
            if times.len() >= MAX_RECORDINGS_PER_NETWORK_HOUR {
                return Err(GuestError::TooManyRecordings);
            }
            times.push_back(now);
        }
        if let Some(visit) = visits.live.get_mut(guest) {
            visit.recordings += 1;
            visit.reserved_bytes += bytes;
            visit.in_rooms = true;
        }
        Ok(())
    }

    /// `guest` is about to ask to join a room: from now on a room may hold their request.
    pub fn note_knock(&self, guest: &AccountId) {
        let mut visits = self.lock();
        if let Some(visit) = visits.live.get_mut(guest) {
            visit.in_rooms = true;
        } else if let Some(ending) = visits.ending.get_mut(guest) {
            ending.in_rooms = true;
        }
    }

    /// `guest`'s upload of `bytes` was kept: its reservation goes, and the visit is charged
    /// for the recording it holds now, whichever of several uploads that turned out to be.
    pub async fn recorded(&self, guest: &AccountId, bytes: usize) {
        let held = match &self.voices {
            Some(voices) => voices.guest_sample_bytes(guest).await.unwrap_or(bytes),
            None => bytes,
        };
        if let Some(visit) = self.lock().live.get_mut(guest) {
            visit.reserved_bytes = visit.reserved_bytes.saturating_sub(bytes);
            // Never lower: uploads side by side may be read in any order (counting high is
            // the safe side; a visit's recordings are few).
            visit.audio_bytes = visit.audio_bytes.max(held);
        }
    }

    /// `guest`'s upload of `bytes` was refused: its reservation goes. An upload whose request
    /// was cut short keeps its reservation until the visit ends (it may still be kept).
    pub fn not_recorded(&self, guest: &AccountId, bytes: usize) {
        if let Some(visit) = self.lock().live.get_mut(guest) {
            visit.reserved_bytes = visit.reserved_bytes.saturating_sub(bytes);
        }
    }

    /// The guest signed up as `account`: the visit ends now, and their recording goes to the
    /// account in the background (it must not wait on the provider or the request's time).
    pub fn hand_over(&self, guest: &AccountId, account: &AccountId) {
        self.end(guest, Leftover::HandOver(*account));
    }

    /// The guest declined (or signed in to an account they had): the visit ends now, and
    /// their voice is deleted in the background, retried until it succeeds.
    pub fn forget(&self, guest: &AccountId) {
        self.end(guest, Leftover::Forget);
    }

    fn end(&self, guest: &AccountId, leftover: Leftover) {
        {
            let mut visits = self.lock();
            // Already ending: what it was ended for stands (a late request never turns a
            // sign-up's hand-over into a deletion).
            if let Some(visit) = visits.live.remove(guest) {
                visits.ending.insert(*guest, visit.ended(leftover));
            } else {
                // Ended already (cleaned up or not), yet something of it landed since (a
                // recording or request that finished late): its rooms are looked at again.
                let late = Ending {
                    leftover: Leftover::Forget,
                    network: None,
                    audio_bytes: 0,
                    in_rooms: true,
                };
                visits.ending.entry(*guest).or_insert(late).in_rooms = true;
            }
        }
        let (this, guest) = (self.clone(), *guest);
        tokio::spawn(async move { this.clean_up(guest).await });
    }

    fn lock(&self) -> MutexGuard<'_, Visits> {
        self.visits.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

impl Visits {
    fn audio_bytes(&self) -> usize {
        let live: usize = self
            .live
            .values()
            .map(|visit| visit.audio_bytes + visit.reserved_bytes)
            .sum();
        let ending: usize = self.ending.values().map(|ending| ending.audio_bytes).sum();
        live + ending
    }

    fn count_from(&self, network: Option<NetworkId>) -> usize {
        let live = self.live.values().filter(|g| g.network == network).count();
        let ending = self
            .ending
            .values()
            .filter(|e| e.network == network)
            .count();
        live + ending
    }
}

fn expired(guest: &Guest, now_ms: u64) -> bool {
    now_ms.saturating_sub(guest.started_at_ms) >= GUEST_TTL_MS
        && now_ms.saturating_sub(guest.in_call_at_ms) >= GUEST_CALL_MS
}

mod cleanup;
#[cfg(test)]
mod tests;
