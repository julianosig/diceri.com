use super::*;
use crate::ParticipantProfile;

fn key(seed: u8) -> AccessKey {
    AccessKey::from_random_bytes([seed; 16])
}

fn request(seed: u8) -> JoinRequest {
    let profile = ParticipantProfile {
        name: "Guest".parse().unwrap(),
        output_language: "en".parse().unwrap(),
        voice_id: None,
    };
    JoinRequest::new(
        RequestId::from_parts(1, [seed; 10]),
        AccountId::from_parts(4, [seed; 10]),
        profile,
        key(seed),
    )
}

fn room() -> Room {
    let settings = RoomSettings::default();
    let owner = "ana".parse().unwrap();
    Room::new(
        RoomId::from_parts(1, [1; 10]),
        RoomCode::from_random_bytes([1; 16]),
        key(100),
        owner,
        settings,
    )
}

#[test]
fn open_rooms_admit_everyone_who_asks() {
    let mut room = room();
    room.settings.entry = EntryPolicy::Open;
    room.knock(request(1)).unwrap();
    assert!(room.is_member(&key(1)));
    assert_eq!(room.pending().count(), 0);
}

#[test]
fn host_key_identifies_the_host() {
    let room = room();
    assert!(room.is_host(&key(100)));
    assert!(!room.is_host(&key(1)));
}

#[test]
fn admitted_guest_becomes_member() {
    let mut room = room();
    room.knock(request(1)).unwrap();
    assert!(!room.is_member(&key(1)));
    room.decide(&request(1).id, true).unwrap();
    assert!(room.is_member(&key(1)));
    assert_eq!(room.pending().count(), 0);
}

#[test]
fn an_admitted_guest_is_in_the_call_only_once_seated() {
    let mut room = room();
    room.knock(request(1)).unwrap();
    room.decide(&request(1).id, true).unwrap();
    assert_eq!(room.seat_of_key(&key(1)), None);
    room.claim_seat(request(1).account, "p-guest".to_owned(), Some(&[]), 0)
        .unwrap();
    assert_eq!(room.seat_of_key(&key(1)), Some("p-guest"));
}

#[test]
fn requests_can_only_be_decided_once() {
    let mut room = room();
    room.knock(request(1)).unwrap();
    room.decide(&request(1).id, false).unwrap();
    assert_eq!(
        room.decide(&request(1).id, true),
        Err(RoomRuleError::AlreadyDecided)
    );
    assert!(!room.is_member(&key(1)));
}

#[test]
fn unknown_request_cannot_be_decided() {
    assert_eq!(
        room().decide(&request(9).id, true),
        Err(RoomRuleError::UnknownRequest)
    );
}

#[test]
fn an_ended_call_gives_no_seat() {
    let mut room = room();
    room.end();
    let ana = AccountId::from_parts(1, [1; 10]);
    assert_eq!(
        room.claim_seat(ana, "p-ana".to_owned(), Some(&[]), 0),
        Err(RoomRuleError::Ended)
    );
}

#[test]
fn recording_again_replaces_the_voice_instead_of_taking_a_slot() {
    let mut room = room();
    let ana = AccountId::from_parts(1, [1; 10]);
    for n in 0..Room::MAX_VOICES * 2 {
        room.register_voice(ana, format!("v{n}")).unwrap();
    }
    assert!(room.has_voice_capacity());
    assert!(room.has_voice_of(&ana, &format!("v{}", Room::MAX_VOICES * 2 - 1)));
    assert!(!room.has_voice_of(&ana, "v0"));
}

#[test]
fn voices_belong_to_whoever_recorded_them_and_make_way() {
    let mut room = room();
    let ana = AccountId::from_parts(1, [1; 10]);
    let bob = AccountId::from_parts(2, [2; 10]);
    // Everyone here was let in: their voices are in use, none gives way.
    room.knock(admitted(ana)).unwrap();
    room.register_voice(ana, "v1".to_owned()).unwrap();
    assert!(room.has_voice_of(&ana, "v1"));
    assert!(!room.has_voice_of(&bob, "v1"));
    assert!(!room.has_voice_of(&ana, "someone-elses"));
    for n in 1..Room::MAX_VOICES {
        let seed = u8::try_from(n).unwrap() + 10;
        let caller = AccountId::from_parts(3, [seed; 10]);
        room.knock(admitted(caller)).unwrap();
        room.register_voice(caller, format!("v{}", n + 1)).unwrap();
    }
    // Full, a newcomer still records: someone let in who never came in makes way.
    assert!(room.register_voice(bob, "extra".to_owned()).is_ok());
    // Someone with a voice here can still record again.
    assert!(room.has_voice_capacity_for(&ana));
    assert!(room.register_voice(ana, "again".to_owned()).is_ok());
}

#[test]
fn an_ended_room_refuses_everything_new() {
    let mut room = room();
    assert_eq!(room.ensure_open(), Ok(()));
    room.end();
    assert!(room.is_ended());
    assert_eq!(room.ensure_open(), Err(RoomRuleError::Ended));
}

#[test]
fn pending_requests_are_capped() {
    let mut room = room();
    for seed in 0..20 {
        room.knock(request(seed)).unwrap();
    }
    assert_eq!(room.knock(request(50)), Err(RoomRuleError::TooManyPending));
}

#[test]
fn asking_again_replaces_the_earlier_request() {
    let mut room = room();
    let first = request(1);
    let mut again = request(2);
    again.account = first.account;
    room.knock(first).unwrap();
    room.knock(again).unwrap();
    assert_eq!(room.pending().count(), 1);
}

#[test]
fn a_withdrawn_request_frees_its_place() {
    let mut room = room();
    let waiting = request(1);
    let account = waiting.account;
    room.knock(waiting).unwrap();
    room.withdraw_requests_of(&account);
    assert_eq!(room.pending().count(), 0);
}

/// Fills the room's voices: `requested(n)` is the request (if any) the `n`th one came with.
fn fill_voices(room: &mut Room, requested: impl Fn(u8, AccountId) -> Option<JoinRequest>) {
    for n in 0..u8::try_from(Room::MAX_VOICES).unwrap() {
        let account = AccountId::from_parts(5, [n; 10]);
        if let Some(request) = requested(n, account) {
            room.knock(request).unwrap();
        }
        room.register_voice(account, format!("v{n}")).unwrap();
    }
}

fn voice_of(room: &Room, n: u8) -> Option<&str> {
    room.voice_of(&AccountId::from_parts(5, [n; 10]))
}

fn request_of(account: AccountId) -> JoinRequest {
    let mut request = request(99);
    request.account = account;
    request
}

fn admitted(account: AccountId) -> JoinRequest {
    let mut request = request_of(account);
    request.status = RequestStatus::Admitted;
    request
}

fn newcomer_records(room: &mut Room) {
    let late = AccountId::from_parts(6, [6; 10]);
    assert!(room.has_voice_capacity_for(&late));
    room.register_voice(late, "late".to_owned()).unwrap();
}

#[test]
fn a_voice_nobody_came_in_with_gives_its_slot_to_the_next() {
    let mut room = room();
    // The first knocked; the second never did, and makes way.
    fill_voices(&mut room, |n, account| {
        (n == 0).then(|| request_of(account))
    });
    newcomer_records(&mut room);
    assert!(voice_of(&room, 0).is_some());
    assert!(voice_of(&room, 1).is_none());
}

#[test]
fn a_denied_request_holds_no_voice() {
    let mut room = room();
    fill_voices(&mut room, |_, account| {
        let mut denied = request_of(account);
        denied.status = RequestStatus::Denied;
        Some(denied)
    });
    newcomer_records(&mut room);
}

#[test]
fn waiting_with_a_voice_never_keeps_others_from_recording() {
    let mut room = room();
    // A room holds only so many waiting: the first ones were let in.
    let let_in = u8::try_from(Room::MAX_VOICES - Room::MAX_PENDING_REQUESTS).unwrap();
    fill_voices(&mut room, |n, account| {
        Some(if n < let_in {
            admitted(account)
        } else {
            request_of(account)
        })
    });
    newcomer_records(&mut room);
    // The one waiting longest made way, before anyone let in.
    assert!(voice_of(&room, let_in).is_none());
    assert!(voice_of(&room, 0).is_some());
}

#[test]
fn let_in_without_coming_in_gives_way_last() {
    let mut room = room();
    fill_voices(&mut room, |_, account| Some(admitted(account)));
    newcomer_records(&mut room);
    assert!(voice_of(&room, 0).is_none());
}

#[test]
fn one_networks_guests_wait_with_only_a_few_requests() {
    let mut room = room();
    let peers: Vec<AccountId> = (0..5).map(|n| AccountId::from_parts(7, [n; 10])).collect();
    for peer in &peers[..Room::MAX_PENDING_PER_NETWORK] {
        room.knock_among(request_of(*peer), &peers).unwrap();
    }
    let next = request_of(peers[Room::MAX_PENDING_PER_NETWORK]);
    assert_eq!(
        room.knock_among(next, &peers),
        Err(RoomRuleError::TooManyPending)
    );
}

#[test]
fn someone_already_let_in_comes_back_without_asking_again() {
    let mut room = room();
    let guest = AccountId::from_parts(7, [1; 10]);
    let first = request_of(guest);
    let first_id = first.id;
    room.knock(first).unwrap();
    assert_eq!(room.pending().count(), 1);
    room.decide(&first_id, true).unwrap();

    // A reload: the new request is let in at once, and is the only one they hold.
    let mut back = request_of(guest);
    back.id = RequestId::from_parts(2, [2; 10]);
    let back_id = back.id;
    room.knock(back).unwrap();
    assert_eq!(room.pending().count(), 0);
    assert_eq!(
        room.request(&back_id).unwrap().status,
        RequestStatus::Admitted
    );
    assert!(room.request(&first_id).is_none());
}
