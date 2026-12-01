//! Guests (ADR 0019): joining someone else's room without an account, and keeping the voice
//! recorded on the way when signing up after the call.
#![allow(
    clippy::unwrap_used,
    clippy::indexing_slicing,
    reason = "tests fail loudly"
)]

mod support;

use axum::Router;
use axum::http::StatusCode;
use serde_json::{Value, json};
use support::{PASSWORD, app, app_with_voices, create_room, exchange, headers, post_bytes_as, wav};

/// Starts a guest visit; returns its `Cookie` header.
async fn start_guest(app: &Router) -> String {
    let (status, cookie, _) = exchange(app, "POST", "/api/v1/guests", &[], None).await;
    assert_eq!(status, StatusCode::CREATED);
    cookie.unwrap().split(';').next().unwrap().to_owned()
}

fn profile() -> Value {
    json!({ "name": "Eve", "outputLanguage": "pt-BR" })
}

async fn knock_as(app: &Router, code: &str, cookie: &str) -> StatusCode {
    let uri = format!("/api/v1/rooms/{code}/requests");
    let (status, _, _) = exchange(
        app,
        "POST",
        &uri,
        &headers(None, Some(cookie)),
        Some(profile()),
    )
    .await;
    status
}

#[tokio::test]
async fn a_guest_asks_to_join_without_an_account() {
    let app = app(true);
    let (code, _) = create_room(&app).await;
    let guest = start_guest(&app).await;
    assert_eq!(knock_as(&app, &code, &guest).await, StatusCode::CREATED);
}

#[tokio::test]
async fn starting_again_keeps_the_visit() {
    let app = app(true);
    let guest = start_guest(&app).await;
    let (status, cookie, _) = exchange(
        &app,
        "POST",
        "/api/v1/guests",
        &headers(None, Some(&guest)),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(cookie, None);
}

#[tokio::test]
async fn no_thanks_ends_the_visit() {
    let app = app(true);
    let (code, _) = create_room(&app).await;
    let guest = start_guest(&app).await;
    let (status, cookie, _) = exchange(
        &app,
        "DELETE",
        "/api/v1/guests/me",
        &headers(None, Some(&guest)),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::NO_CONTENT);
    assert!(cookie.unwrap().contains("Max-Age=0"));
    assert_eq!(
        knock_as(&app, &code, &guest).await,
        StatusCode::UNAUTHORIZED
    );
}

#[tokio::test]
async fn signing_up_after_the_call_keeps_the_guests_voice() {
    let app = app_with_voices();
    let (code, _) = create_room(&app).await;
    let guest = start_guest(&app).await;
    let uri = format!("/api/v1/rooms/{code}/voices");
    let (status, _) = post_bytes_as(&app, &guest, &uri, Some("audio/wav"), wav(3_000, true)).await;
    assert_eq!(status, StatusCode::CREATED);

    let body = json!({ "username": "eve", "password": PASSWORD, "mascot": "dragon" });
    let (status, cookie, _) = exchange(
        &app,
        "POST",
        "/api/v1/accounts",
        &headers(None, Some(&guest)),
        Some(body),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED);
    let session = cookie.unwrap().split(';').next().unwrap().to_owned();
    // The recording moves to the account in the background, right after the sign-up.
    let mut has_voice = false;
    for _ in 0..100 {
        let (_, _, me) = exchange(
            &app,
            "GET",
            "/api/v1/accounts/me",
            &headers(None, Some(&session)),
            None,
        )
        .await;
        has_voice = me["hasVoice"] == json!(true);
        if has_voice {
            break;
        }
        tokio::time::sleep(std::time::Duration::from_millis(20)).await;
    }
    assert!(has_voice);
    // The visit ended with the sign-up.
    assert_eq!(
        knock_as(&app, &code, &guest).await,
        StatusCode::UNAUTHORIZED
    );
}

#[tokio::test]
async fn a_guest_whose_visit_ended_gets_no_more_credentials() {
    let app = app(true);
    let (code, _) = support::create_room_with(&app, json!({ "entry": "open" })).await;
    let guest = start_guest(&app).await;
    let uri = format!("/api/v1/rooms/{code}/requests");
    let (status, _, knock) = exchange(
        &app,
        "POST",
        &uri,
        &headers(None, Some(&guest)),
        Some(profile()),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED);
    let outcome = format!("{uri}/{}", knock["requestId"].as_str().unwrap());
    let key = knock["requestKey"].as_str().unwrap();
    let (status, _, _) = exchange(&app, "GET", &outcome, &headers(Some(key), None), None).await;
    assert_eq!(status, StatusCode::OK);

    exchange(
        &app,
        "DELETE",
        "/api/v1/guests/me",
        &headers(None, Some(&guest)),
        None,
    )
    .await;
    // Refused at once; once cleaned up, the request is gone altogether.
    let (status, _, _) = exchange(&app, "GET", &outcome, &headers(Some(key), None), None).await;
    assert!(matches!(
        status,
        StatusCode::FORBIDDEN | StatusCode::NOT_FOUND
    ));
}
