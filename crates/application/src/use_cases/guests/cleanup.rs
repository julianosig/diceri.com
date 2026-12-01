//! What ended visits leave behind, cleaned up apart from any request: their places in rooms
//! (requests, so their credentials stop, and voice slots), their recording (handed to the
//! account they signed up as), and their clone. Anything that fails is retried each minute,
//! and the provider's guest clones are compared with the visits every few minutes.

use std::collections::HashSet;
use std::sync::PoisonError;
use std::sync::atomic::Ordering;

use diceri_domain::{AccountId, Room};
use futures_util::future::join_all;

use super::{GuestService, Leftover, expired};
use crate::use_cases::VoiceError;

/// How often the provider's guest clones are compared with the visits.
const RECONCILE_EVERY_MS: u64 = 10 * 60 * 1000;

impl GuestService {
    /// Once a minute: ends visits that ran out, cleans up every ended visit (again, when an
    /// earlier try failed), and every few minutes deletes guest clones no visit knows. Runs
    /// at most once at a time.
    pub async fn sweep(&self) {
        if self.sweeping.swap(true, Ordering::AcqRel) {
            return;
        }
        let now = self.clock.now_ms();
        let ending: Vec<AccountId> = {
            let mut visits = self.lock();
            let ran_out: Vec<AccountId> = visits
                .live
                .iter()
                .filter(|(_, visit)| expired(visit, now))
                .map(|(id, _)| *id)
                .collect();
            for id in ran_out {
                if let Some(visit) = visits.live.remove(&id) {
                    visits.ending.insert(id, visit.ended(Leftover::Forget));
                }
            }
            // Only the last hour of recordings is ever looked at.
            visits.recorded.retain(|_, times| {
                times
                    .back()
                    .is_some_and(|at| now.saturating_sub(*at) < super::HOUR_MS)
            });
            visits.ending.keys().copied().collect()
        };
        join_all(ending.into_iter().map(|guest| self.clean_up(guest))).await;
        if self.reconcile_due(now) {
            match self.reconcile_clones().await {
                Ok(deleted) => log_reconciled(deleted),
                Err(error) => warn_failed(None, &error),
            }
        }
        self.sweeping.store(false, Ordering::Release);
    }

    /// Deletes every guest clone at the provider that no visit (live or ending) knows: left
    /// by an API restart or a deletion that failed. At startup that is all of them. The
    /// visits are read after the listing, so a guest who records meanwhile is known.
    pub async fn reconcile_clones(&self) -> Result<usize, VoiceError> {
        let Some(voices) = &self.voices else {
            return Ok(0);
        };
        let listed = voices.guest_clones().await?;
        let known: HashSet<AccountId> = {
            let visits = self.lock();
            visits
                .live
                .keys()
                .chain(visits.ending.keys())
                .copied()
                .collect()
        };
        let (mut deleted, mut first_error) = (0, None);
        for (owner, voice) in listed {
            if known.contains(&owner) {
                continue;
            }
            // One the provider refuses never keeps the rest.
            match voices.delete_clone(&voice).await {
                Ok(()) => deleted += 1,
                Err(error) => {
                    first_error.get_or_insert(error);
                }
            }
        }
        first_error.map_or(Ok(deleted), Err)
    }

    /// Cleans up one ended visit, one cleanup at a time each; on failure it stays for the
    /// next sweep.
    pub(super) async fn clean_up(&self, guest: AccountId) {
        if !self.lock().cleaning.insert(guest) {
            return;
        }
        self.clean_up_alone(guest).await;
        self.lock().cleaning.remove(&guest);
    }

    /// Rooms first (its requests go, so no more credentials), then the voice (waiting for any
    /// recording still finishing), then rooms again, for a voice registered meanwhile. A
    /// visit that never recorded nor asked to join left nothing in rooms: they are not read.
    async fn clean_up_alone(&self, guest: AccountId) {
        let looked = self
            .lock()
            .ending
            .get(&guest)
            .map(|e| (e.leftover, e.in_rooms));
        let Some((leftover, in_rooms)) = looked else {
            return;
        };
        if in_rooms && let Err(error) = self.leave_rooms(guest).await {
            return warn_failed(Some(&guest), &error);
        }
        if let Some(voices) = &self.voices {
            if let Leftover::HandOver(account) = leftover {
                if let Err(error) = voices.hand_over(&guest, &account).await {
                    return warn_failed(Some(&guest), &error);
                }
                // Handed over once: a retry must never copy it back after the account's
                // owner deleted it.
                self.set_leftover(guest, Leftover::Forget);
            }
            if let Err(error) = voices.forget_guest(&guest).await {
                return warn_failed(Some(&guest), &error);
            }
        }
        if in_rooms && let Err(error) = self.leave_rooms(guest).await {
            return warn_failed(Some(&guest), &error);
        }
        // Done, unless something of it reached a room meanwhile (a late request): then the
        // next sweep takes it out.
        let mut visits = self.lock();
        if visits
            .ending
            .get(&guest)
            .is_some_and(|e| e.in_rooms == in_rooms)
        {
            visits.ending.remove(&guest);
        }
    }

    fn set_leftover(&self, guest: AccountId, leftover: Leftover) {
        if let Some(ending) = self.lock().ending.get_mut(&guest) {
            ending.leftover = leftover;
        }
    }

    /// Takes the guest out of every open room: their requests (so no more credentials) and
    /// their voice (its slot is free again).
    async fn leave_rooms(&self, guest: AccountId) -> Result<(), VoiceError> {
        for room in self.rooms.live_rooms().await? {
            let voice = room.voice_of(&guest).map(str::to_owned);
            if voice.is_none() && !room.has_request_of(&guest) {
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

    fn reconcile_due(&self, now_ms: u64) -> bool {
        let mut last = self
            .last_reconciled_ms
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        let due = now_ms.saturating_sub(*last) >= RECONCILE_EVERY_MS;
        if due {
            *last = now_ms;
        }
        due
    }
}

fn log_reconciled(deleted: usize) {
    if deleted > 0 {
        tracing::info!(deleted, "guest clones no visit knows deleted");
    }
}

fn warn_failed(guest: Option<&AccountId>, error: &VoiceError) {
    tracing::warn!(%error, guest_id = ?guest, "guest leftovers not cleaned up yet");
}
