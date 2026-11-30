//! The service's capacity: how many calls are live or about to be, counted by owner.

use std::collections::{HashMap, HashSet};
use std::sync::PoisonError;

use diceri_domain::{RoomId, Username};

use crate::ports::RoomRepository;

/// An owner's place in the service's capacity is held at least this long after they are
/// let in: their join credentials (2-minute media tokens) can be used until then.
pub(super) const RESERVATION_MS: u64 = 150_000;

/// Calls counted against the service's capacity, by owner: those someone was in at the last
/// look, and owners let in whose place is still held.
#[derive(Debug, Default)]
pub(super) struct LiveCalls {
    pub(super) in_call: HashSet<RoomId>,
    pub(super) live_owners: HashSet<Username>,
    /// When each owner was let in (Unix ms).
    pub(super) admitted: HashMap<Username, u64>,
    /// When the media server last answered about each owner's call (Unix ms).
    observed: HashMap<Username, u64>,
    /// The latest join reported in each call, numbered across all calls (never reused).
    joins: HashMap<RoomId, u64>,
    last_join: u64,
}

impl LiveCalls {
    /// What the minute saw: the calls someone is in, and the owners whose call the media
    /// server answered about (`seen_owners`); an owner it could not answer about keeps
    /// their last answer.
    pub(super) fn update(
        &mut self,
        in_call: HashSet<RoomId>,
        live_owners: HashSet<Username>,
        seen_owners: &HashSet<Username>,
        now_ms: u64,
    ) {
        for owner in seen_owners {
            self.observed.insert(owner.clone(), now_ms);
        }
        // Join marks only matter for calls still counted (a finish then never frees them).
        self.joins.retain(|room, _| in_call.contains(room));
        self.in_call = in_call;
        self.live_owners = live_owners;
    }

    /// Frees places no longer held. A place is held until its credentials expire and then,
    /// until the media server has answered about that call after they could last be used:
    /// a call that may have just connected is never given away on a guess. An owner seen
    /// live is counted as live anyway.
    pub(super) fn release_expired(&mut self, now_ms: u64) {
        let observed = &self.observed;
        self.admitted.retain(|owner, at| {
            let expired = now_ms.saturating_sub(*at) >= RESERVATION_MS;
            let answered_since = observed
                .get(owner)
                .is_some_and(|seen| *seen >= at.saturating_add(RESERVATION_MS));
            !(expired && answered_since)
        });
        // Answers only matter for places still held.
        let admitted = &self.admitted;
        self.observed
            .retain(|owner, _| admitted.contains_key(owner));
    }

    /// Owners holding a reservation.
    pub(super) fn reserved(&self) -> Vec<Username> {
        self.admitted.keys().cloned().collect()
    }

    /// Distinct owners with a call live or about to be: one call never counts twice.
    pub(super) fn live_count(&self) -> usize {
        let reserved = self
            .admitted
            .keys()
            .filter(|owner| !self.live_owners.contains(*owner))
            .count();
        self.live_owners.len() + reserved
    }
}

impl super::MeteringService {
    /// Calls counted against the service's capacity now.
    #[cfg(test)]
    pub(crate) fn live_calls(&self) -> usize {
        self.calls
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .live_count()
    }

    /// Someone connected to `room`'s call (a media server event): it counts at once.
    pub fn note_live(&self, room: RoomId, owner: Username) {
        let mut calls = self.calls.lock().unwrap_or_else(PoisonError::into_inner);
        calls.last_join += 1;
        let mark = calls.last_join;
        calls.joins.insert(room, mark);
        calls.in_call.insert(room);
        calls.live_owners.insert(owner);
    }

    /// The latest join reported in `room`'s call, to hand back to `note_finished`.
    #[must_use]
    pub fn join_mark(&self, room: RoomId) -> u64 {
        let calls = self.calls.lock().unwrap_or_else(PoisonError::into_inner);
        calls.joins.get(&room).copied().unwrap_or(0)
    }

    /// `room`'s media room closed: it stops counting (a reservation still holds its time),
    /// unless someone joined since `mark` (from `join_mark`, taken before checking the call
    /// was empty). `owner` is `None` when they already have another call, which keeps counting.
    pub fn note_finished(&self, room: RoomId, owner: Option<&Username>, mark: u64) {
        let mut calls = self.calls.lock().unwrap_or_else(PoisonError::into_inner);
        if calls.joins.get(&room).copied().unwrap_or(0) != mark {
            return;
        }
        calls.joins.remove(&room);
        calls.in_call.remove(&room);
        if let Some(owner) = owner {
            calls.live_owners.remove(owner);
        }
    }
}

/// The owners of `rooms`.
pub(super) async fn owners_of(
    repository: &dyn RoomRepository,
    rooms: &HashSet<RoomId>,
) -> HashSet<Username> {
    let mut owners = HashSet::new();
    for room in rooms {
        if let Ok(Some(stored)) = repository.find_by_id(room).await {
            owners.insert(stored.owner);
        }
    }
    owners
}

/// Those of `owners` with no room open any more, from one look at the rooms.
pub(super) async fn without_live_room(
    repository: &dyn RoomRepository,
    owners: Vec<Username>,
) -> Vec<Username> {
    if owners.is_empty() {
        return Vec::new();
    }
    let Ok(live) = repository.live_rooms().await else {
        return Vec::new();
    };
    let open: HashSet<Username> = live.into_iter().map(|room| room.owner).collect();
    owners
        .into_iter()
        .filter(|owner| !open.contains(owner))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ana() -> Username {
        "ana".parse().unwrap()
    }

    #[test]
    fn a_place_is_freed_only_after_an_answer_from_after_its_credentials_expired() {
        let mut calls = LiveCalls::default();
        calls.admitted.insert(ana(), 0);
        // Expired, but nothing has been seen since the credentials could last be used.
        calls.release_expired(RESERVATION_MS + 1);
        assert_eq!(calls.live_count(), 1);
        // An answer from before the credentials ran out proves nothing.
        calls.update(
            HashSet::new(),
            HashSet::new(),
            &HashSet::from([ana()]),
            100_000,
        );
        calls.release_expired(RESERVATION_MS + 1);
        assert_eq!(calls.live_count(), 1);
        // A later answer showing the call empty frees it.
        calls.update(
            HashSet::new(),
            HashSet::new(),
            &HashSet::from([ana()]),
            RESERVATION_MS,
        );
        calls.release_expired(RESERVATION_MS + 1);
        assert_eq!(calls.live_count(), 0);
    }
}
