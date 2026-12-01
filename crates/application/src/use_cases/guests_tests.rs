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

fn network(seed: u8) -> NetworkId {
    NetworkId::from_hash([seed; 32])
}

#[tokio::test]
async fn a_guest_is_known_by_their_key_until_their_visit_ends() {
    let (guests, clock) = guests();
    let (id, key) = guests.start(None).unwrap();
    let (other, _) = guests.start(None).unwrap();
    assert_ne!(id, other);
    assert_eq!(guests.authenticate(&key), Some(id));
    clock.0.fetch_add(GUEST_TTL_MS, Ordering::Relaxed);
    assert_eq!(guests.authenticate(&key), None);
    guests.sweep().await;
    assert!(!guests.is_live(&id));
    // Their call credentials stop working too.
    assert!(guests.has_ended(&id));
}

#[tokio::test]
async fn a_visit_never_ends_during_a_call() {
    let (guests, clock) = guests();
    let (id, key) = guests.start(None).unwrap();
    clock.0.fetch_add(GUEST_TTL_MS - 1, Ordering::Relaxed);
    guests.in_call(&id);
    clock.0.fetch_add(60 * 60 * 1000, Ordering::Relaxed);
    guests.sweep().await;
    assert_eq!(guests.authenticate(&key), Some(id));
}

#[tokio::test]
async fn a_guest_who_declines_or_signs_up_is_gone() {
    let (guests, _) = guests();
    let (declined, declined_key) = guests.start(None).unwrap();
    let (signed_up, signed_up_key) = guests.start(None).unwrap();
    guests.forget(&declined).await.unwrap();
    let account = AccountId::from_parts(1, [1; 10]);
    guests.hand_over(&signed_up, &account).await.unwrap();
    assert_eq!(guests.authenticate(&declined_key), None);
    assert_eq!(guests.authenticate(&signed_up_key), None);
    assert!(guests.has_ended(&declined) && guests.has_ended(&signed_up));
    assert!(!guests.has_ended(&account));
}

#[test]
fn one_network_takes_only_a_few_places() {
    let (guests, _) = guests();
    for _ in 0..MAX_GUESTS_PER_NETWORK {
        guests.start(Some(network(1))).unwrap();
    }
    assert_eq!(
        guests.start(Some(network(1))).unwrap_err(),
        GuestError::NetworkFull
    );
    assert!(guests.start(Some(network(2))).is_ok());
}

#[test]
fn only_so_many_guests_at_once() {
    let (guests, _) = guests();
    for _ in 0..MAX_GUESTS {
        guests.start(None).unwrap();
    }
    assert_eq!(guests.start(None).unwrap_err(), GuestError::Full);
}

#[test]
fn a_visit_records_only_a_few_voices() {
    let (guests, _) = guests();
    let (id, _) = guests.start(None).unwrap();
    for _ in 0..MAX_RECORDINGS_PER_VISIT {
        guests.note_recording(&id).unwrap();
    }
    assert_eq!(
        guests.note_recording(&id).unwrap_err(),
        GuestError::TooManyRecordings
    );
}
