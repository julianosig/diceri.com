//! Who to remove from a call (ADR 0018), shared by media events and the minute sweep. The
//! media server removes by identity, so a decision is confirmed by a second look a moment
//! later: only people still beyond the call's size with the same seat grant, and listeners
//! still surplus, are removed. A reconnect or a seat granted in between is never hit.

use std::time::Duration;

use diceri_domain::{RoomId, surplus_listeners};

use crate::ports::{MediaPresence, RoomRepository};

/// Long enough for a reconnecting person to be seen again. None in unit tests (no waiting).
const CONFIRM_AFTER: Duration = if cfg!(test) {
    Duration::ZERO
} else {
    Duration::from_secs(1)
};

/// One identity to remove and, for a person, when their seat was granted.
type Decision = (String, Option<u64>);

/// The identities to remove from `room`'s call now; none when the media server or the
/// rooms cannot say (the next look tries again).
pub(crate) async fn confirmed_removals(
    presence: &dyn MediaPresence,
    rooms: &dyn RoomRepository,
    room: &RoomId,
) -> Vec<String> {
    let first = decide(presence, rooms, room).await.unwrap_or_default();
    if first.is_empty() {
        return Vec::new();
    }
    tokio::time::sleep(CONFIRM_AFTER).await;
    let Some(second) = decide(presence, rooms, room).await else {
        return Vec::new();
    };
    first
        .into_iter()
        .filter(|decision| second.contains(decision))
        .map(|(identity, _)| identity)
        .collect()
}

/// One look: the call first, the room after it, so a seat granted meanwhile is counted.
async fn decide(
    presence: &dyn MediaPresence,
    rooms: &dyn RoomRepository,
    room: &RoomId,
) -> Option<Vec<Decision>> {
    let members = presence.call_members(room).await.ok()?;
    let stored = rooms.find_by_id(room).await.ok()??;
    let people = stored
        .beyond_size(&members.people)
        .into_iter()
        .map(|identity| {
            let granted = stored.seat_granted_at(&identity);
            (identity, granted)
        });
    let listeners = surplus_listeners(&members.people, &members.listeners)
        .into_iter()
        .map(|identity| (identity, None));
    Some(people.chain(listeners).collect())
}

#[cfg(test)]
mod tests {
    use std::sync::{Arc, Mutex};

    use async_trait::async_trait;
    use diceri_domain::Room;

    use super::*;
    use crate::ports::{CallMembers, LiveRoom, MediaAccessError};
    use crate::test_support::{InMemoryRooms, owner, private_room, room_service};

    /// Answers each look with the next snapshot of people, the last one repeating.
    struct Looks(Mutex<Vec<Vec<&'static str>>>);

    #[async_trait]
    impl MediaPresence for Looks {
        async fn live_rooms(&self) -> Result<Vec<LiveRoom>, MediaAccessError> {
            Ok(Vec::new())
        }

        async fn open_rooms(&self) -> Result<Vec<RoomId>, MediaAccessError> {
            Ok(Vec::new())
        }

        async fn identities_in(&self, _: &RoomId) -> Result<Vec<String>, MediaAccessError> {
            let mut looks = self.0.lock().unwrap();
            let next = if looks.len() > 1 {
                looks.remove(0)
            } else {
                looks[0].clone()
            };
            Ok(next.into_iter().map(str::to_owned).collect())
        }

        async fn call_members(&self, room: &RoomId) -> Result<CallMembers, MediaAccessError> {
            Ok(CallMembers {
                people: self.identities_in(room).await?,
                listeners: Vec::new(),
            })
        }
    }

    async fn call_of_two() -> (Arc<InMemoryRooms>, Room) {
        let rooms = Arc::new(InMemoryRooms::default());
        let room = room_service(rooms.clone())
            .open(&owner(), private_room(), 2)
            .await
            .unwrap();
        let seat = |room: &mut Room| {
            room.claim_seat(owner().id, "p-owner".to_owned(), None, 0)
                .map(|_| ())
        };
        rooms.modify(&room.id, Box::new(seat)).await.unwrap();
        (rooms, room)
    }

    #[tokio::test]
    async fn someone_still_beyond_the_size_on_the_second_look_is_removed() {
        let (rooms, room) = call_of_two().await;
        let looks = Looks(Mutex::new(vec![vec!["p-owner", "p-a", "p-b"]]));
        let removals = confirmed_removals(&looks, rooms.as_ref(), &room.id).await;
        assert_eq!(removals, vec!["p-b".to_owned()]);
    }

    #[tokio::test]
    async fn someone_whose_place_freed_up_by_the_second_look_stays() {
        let (rooms, room) = call_of_two().await;
        // "p-a" left between the looks: "p-b" now fits and is not removed.
        let looks = Looks(Mutex::new(vec![
            vec!["p-owner", "p-a", "p-b"],
            vec!["p-owner", "p-b"],
        ]));
        let removals = confirmed_removals(&looks, rooms.as_ref(), &room.id).await;
        assert_eq!(removals, Vec::<String>::new());
    }
}
