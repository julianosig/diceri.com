use std::sync::atomic::{AtomicU64, Ordering};

use diceri_domain::{JoinRequest, ParticipantProfile, RequestId, Room, RoomId};

use super::*;
use crate::test_support::{
    CountingRandom, FakeClock, InMemoryRooms, SequentialIds, owner, private_room, room_service,
};

struct Fixture {
    guests: GuestService,
    clock: Arc<FakeClock>,
    rooms: Arc<InMemoryRooms>,
}

fn fixture() -> Fixture {
    let clock = Arc::new(FakeClock(AtomicU64::new(1_000)));
    let rooms = Arc::new(InMemoryRooms::default());
    let guests = GuestService::new(
        Arc::new(SequentialIds::default()),
        Arc::new(CountingRandom::default()),
        clock.clone(),
        rooms.clone(),
        None,
    );
    Fixture {
        guests,
        clock,
        rooms,
    }
}

fn network(seed: u8) -> NetworkId {
    NetworkId::from_hash([seed; 32])
}

#[tokio::test]
async fn a_guest_is_known_by_their_key_until_their_visit_ends() {
    let f = fixture();
    let (id, key) = f.guests.start(None).unwrap();
    let (other, _) = f.guests.start(None).unwrap();
    assert_ne!(id, other);
    assert_eq!(f.guests.authenticate(&key), Some(id));
    f.clock.0.fetch_add(GUEST_TTL_MS, Ordering::Relaxed);
    assert_eq!(f.guests.authenticate(&key), None);
    // Past its time, a visit gets no more call credentials, even before the sweep.
    assert!(!f.guests.admit_to_call(&id));
    f.guests.sweep().await;
    assert!(!f.guests.is_live(&id));
}

#[tokio::test]
async fn a_visit_never_ends_during_a_call() {
    let f = fixture();
    let (id, key) = f.guests.start(None).unwrap();
    f.clock.0.fetch_add(GUEST_TTL_MS - 1, Ordering::Relaxed);
    assert!(f.guests.admit_to_call(&id));
    f.clock.0.fetch_add(60 * 60 * 1000, Ordering::Relaxed);
    f.guests.sweep().await;
    assert_eq!(f.guests.authenticate(&key), Some(id));
}

/// Opens a room and puts `guest`'s request (and a voice) in it, as asking to join does.
async fn knock_in_a_room(f: &Fixture, guest: AccountId, key: AccessKey) -> RoomId {
    let room = room_service(f.rooms.clone())
        .open(&owner(), private_room(), 2)
        .await
        .unwrap();
    let profile = ParticipantProfile {
        name: "Eve".parse().unwrap(),
        output_language: "en".parse().unwrap(),
        voice_id: None,
    };
    let request = JoinRequest::new(RequestId::from_parts(1, [1; 10]), guest, profile, key);
    let knock = move |room: &mut Room| {
        room.knock(request)?;
        room.register_voice(guest, "voice".to_owned())
    };
    f.rooms.modify(&room.id, Box::new(knock)).await.unwrap();
    room.id
}

#[tokio::test]
async fn an_ended_visit_leaves_the_rooms_and_gets_no_credentials() {
    let f = fixture();
    let (guest, key) = f.guests.start(None).unwrap();
    f.guests.note_knock(&guest);
    let room = knock_in_a_room(&f, guest, key).await;

    f.guests.forget(&guest);
    assert!(!f.guests.admit_to_call(&guest));
    f.guests.sweep().await;
    let room = f.rooms.find_by_id(&room).await.unwrap().unwrap();
    assert!(!room.has_request_of(&guest));
    // Its voice slot is free again too.
    assert_eq!(room.voice_of(&guest), None);
}

#[tokio::test]
async fn a_request_that_lands_after_cleanup_is_still_withdrawn() {
    let f = fixture();
    let (guest, key) = f.guests.start(None).unwrap();
    // Ended without having been in any room: cleaned up without reading them.
    f.guests.forget(&guest);
    f.guests.sweep().await;
    assert!(f.guests.lock().ending.is_empty());
    // A request that was already past the door lands now; the handler notices and says so.
    let room = knock_in_a_room(&f, guest, key).await;
    f.guests.forget(&guest);
    f.guests.sweep().await;
    let room = f.rooms.find_by_id(&room).await.unwrap().unwrap();
    assert!(!room.has_request_of(&guest));
}

#[tokio::test]
async fn a_guest_who_declines_or_signs_up_is_gone() {
    let f = fixture();
    let (declined, declined_key) = f.guests.start(None).unwrap();
    let (signed_up, signed_up_key) = f.guests.start(None).unwrap();
    f.guests.forget(&declined);
    f.guests
        .hand_over(&signed_up, &AccountId::from_parts(1, [1; 10]));
    assert_eq!(f.guests.authenticate(&declined_key), None);
    assert_eq!(f.guests.authenticate(&signed_up_key), None);
    f.guests.sweep().await;
    assert!(f.guests.lock().ending.is_empty());
}

#[tokio::test]
async fn one_network_takes_only_a_few_places() {
    let f = fixture();
    for _ in 0..MAX_GUESTS_PER_NETWORK {
        f.guests.start(Some(network(1))).unwrap();
    }
    assert_eq!(
        f.guests.start(Some(network(1))).unwrap_err(),
        GuestError::NetworkFull
    );
    assert!(f.guests.start(Some(network(2))).is_ok());
}

#[test]
fn only_so_many_guests_at_once() {
    let f = fixture();
    for _ in 0..MAX_GUESTS {
        f.guests.start(None).unwrap();
    }
    assert_eq!(f.guests.start(None).unwrap_err(), GuestError::Full);
}

#[tokio::test]
async fn recordings_are_limited_per_visit_and_per_network() {
    let f = fixture();
    let (id, _) = f.guests.start(None).unwrap();
    for _ in 0..MAX_RECORDINGS_PER_VISIT {
        f.guests.note_recording(&id, 1_000).unwrap();
    }
    assert_eq!(
        f.guests.note_recording(&id, 1_000).unwrap_err(),
        GuestError::TooManyRecordings
    );

    // New visits from one network share an hourly budget.
    let mut recorded = 0;
    while recorded < MAX_RECORDINGS_PER_NETWORK_HOUR {
        let (visit, _) = f.guests.start(Some(network(3))).unwrap();
        for _ in 0..2 {
            f.guests.note_recording(&visit, 1_000).unwrap();
            recorded += 1;
        }
        f.guests.forget(&visit);
        f.guests.sweep().await;
    }
    let (visit, _) = f.guests.start(Some(network(3))).unwrap();
    assert_eq!(
        f.guests.note_recording(&visit, 1_000).unwrap_err(),
        GuestError::TooManyRecordings
    );
}

#[tokio::test]
async fn guests_recordings_take_only_so_much_memory() {
    let f = fixture();
    let (first, _) = f.guests.start(None).unwrap();
    let (second, _) = f.guests.start(None).unwrap();
    let big = MAX_GUEST_AUDIO_BYTES - 10;
    // An upload under way holds its space: one side by side does not fit.
    f.guests.note_recording(&first, big).unwrap();
    assert_eq!(
        f.guests.note_recording(&second, 11).unwrap_err(),
        GuestError::Full
    );
    // Refused, it gives the space back.
    f.guests.not_recorded(&first, big);
    f.guests.note_recording(&second, 11).unwrap();
    f.guests.not_recorded(&second, 11);
    // Kept, it holds it for the visit; recording again replaces it once kept.
    f.guests.note_recording(&first, big).unwrap();
    f.guests.recorded(&first, big).await;
    assert_eq!(
        f.guests.note_recording(&second, 11).unwrap_err(),
        GuestError::Full
    );
}

#[tokio::test]
async fn a_late_ending_never_turns_a_hand_over_into_a_deletion() {
    let f = fixture();
    let (guest, _) = f.guests.start(None).unwrap();
    let account = AccountId::from_parts(1, [1; 10]);
    f.guests.hand_over(&guest, &account);
    f.guests.forget(&guest);
    let leftover = f
        .guests
        .lock()
        .ending
        .get(&guest)
        .map(|ending| ending.leftover);
    // Either still to hand over, or already cleaned up; never turned into a plain deletion.
    assert!(
        matches!(leftover, Some(Leftover::HandOver(to)) if to == account) || leftover.is_none()
    );
}

#[tokio::test]
async fn asking_without_getting_credentials_never_prolongs_a_visit() {
    let f = fixture();
    let (id, key) = f.guests.start(None).unwrap();
    f.clock.0.fetch_add(GUEST_TTL_MS - 1, Ordering::Relaxed);
    // An attempt that got no credentials (the call was full, say).
    assert!(f.guests.may_join_call(&id));
    f.clock.0.fetch_add(1, Ordering::Relaxed);
    assert!(!f.guests.may_join_call(&id));
    assert_eq!(f.guests.authenticate(&key), None);
}
