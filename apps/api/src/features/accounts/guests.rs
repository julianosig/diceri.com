//! Guests (ADR 0019): visitors joining someone else's room without an account. A guest's
//! key lives in an `HttpOnly` cookie, apart from the account session's.
//!
//! | Method | Path | Auth |
//! | --- | --- | --- |
//! | POST | `/guests` | — (starts a visit; reuses a valid one) |
//! | DELETE | `/guests/me` | guest cookie ("no thanks": ends the visit; its voice is deleted) |

use std::net::SocketAddr;

use axum::Extension;
use axum::extract::{ConnectInfo, FromRequestParts, State};
use axum::http::header::SET_COOKIE;
use axum::http::request::Parts;
use axum::http::{HeaderMap, HeaderName, HeaderValue, StatusCode};
use axum::response::{AppendHeaders, IntoResponse};
use diceri_application::use_cases::{AccountError, GUEST_TTL_MS, GuestError};
use diceri_domain::{AccessKey, AccountId};

use super::session::{cookie_key, key_from_cookies};
use crate::{ApiError, AppState};

/// Over HTTPS the cookie is `__Host-`: only this exact host can set it, so another subdomain
/// can never plant a visit of its own in a guest's browser.
const SECURE_COOKIE_NAME: &str = "__Host-diceri_guest";
const COOKIE_NAME: &str = "diceri_guest";
/// The server decides when a visit ends (later during a call, ADR 0019); the cookie only
/// has to outlast it.
const COOKIE_MAX_AGE_SECONDS: u64 = GUEST_TTL_MS / 1000 * 3 / 2;

fn cookie_name(secure: bool) -> &'static str {
    if secure {
        SECURE_COOKIE_NAME
    } else {
        COOKIE_NAME
    }
}

/// `Set-Cookie` holding a guest's key (`Some`) or clearing it (`None`).
pub(crate) fn guest_cookie(key: Option<&AccessKey>, secure: bool) -> (HeaderName, HeaderValue) {
    let (value, max_age) = key.map_or(("", 0), |key| (key.expose(), COOKIE_MAX_AGE_SECONDS));
    let (name, secure) = (cookie_name(secure), if secure { "; Secure" } else { "" });
    let cookie =
        format!("{name}={value}; Path=/; HttpOnly; SameSite=Lax; Max-Age={max_age}{secure}");
    // Keys are base62, so the cookie is always a valid header value.
    let header = HeaderValue::from_str(&cookie).unwrap_or(HeaderValue::from_static(""));
    (SET_COOKIE, header)
}

/// The guest whose cookie came with the request, while their visit lasts.
pub(crate) fn guest_of(headers: &HeaderMap, state: &AppState) -> Option<AccountId> {
    state
        .guests
        .authenticate(&cookie_key(headers, cookie_name(state.secure_cookies))?)
}

/// Starts a visit, or keeps the one this browser already has.
pub(crate) async fn start(
    State(state): State<AppState>,
    connect: Option<Extension<ConnectInfo<SocketAddr>>>,
    headers: HeaderMap,
) -> Result<impl IntoResponse, ApiError> {
    if guest_of(&headers, &state).is_some() {
        return Ok(StatusCode::OK.into_response());
    }
    // Told apart like sign-ups (a keyed hash, never the address); in-process tests have no
    // peer.
    let peer = connect.map(|Extension(ConnectInfo(addr))| addr.ip());
    let network = state
        .signup_networks
        .as_ref()
        .and_then(|networks| networks.of(&headers, peer))
        .map(|network| network.id);
    let (guest, key) = state.guests.start(network).map_err(|error| match error {
        GuestError::Full => ApiError::Unavailable("too many guests right now; try again soon"),
        GuestError::NetworkFull | GuestError::TooManyRecordings => {
            ApiError::TooManyRequests(error.to_string())
        }
    })?;
    tracing::info!(guest_id = %guest, "guest visit started");
    let cookie = guest_cookie(Some(&key), state.secure_cookies);
    Ok((StatusCode::CREATED, [cookie]).into_response())
}

/// "No thanks": the visit ends and the guest's voice is deleted.
pub(crate) async fn forget(State(state): State<AppState>, headers: HeaderMap) -> impl IntoResponse {
    // Ended at once; deleting the voice is retried each minute until it succeeds, so the
    // answer is the same either way.
    (
        StatusCode::NO_CONTENT,
        end_visit(&state, &headers, None).await,
    )
}

/// Ends the request's guest visit, if any, as its guest signs up (`account`: their voice
/// is handed over) or in (`None`: forgotten); returns the header clearing the guest cookie
/// (none without a visit).
pub(crate) async fn end_visit(
    state: &AppState,
    headers: &HeaderMap,
    account: Option<&AccountId>,
) -> AppendHeaders<Vec<(HeaderName, HeaderValue)>> {
    if cookie_key(headers, cookie_name(state.secure_cookies)).is_none() {
        return AppendHeaders(Vec::new());
    }
    if let Some(guest) = guest_of(headers, state) {
        let ended = match account {
            Some(account) => state.guests.hand_over(&guest, account).await,
            None => state.guests.forget(&guest).await,
        };
        if let Err(error) = ended {
            tracing::warn!(%error, guest_id = %guest, "guest's voice not handed over or deleted");
        }
    }
    AppendHeaders(vec![guest_cookie(None, state.secure_cookies)])
}

/// Who is calling: a signed-in account, or else a guest (ADR 0019); 401 without either.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Caller {
    pub id: AccountId,
    pub is_guest: bool,
}

impl FromRequestParts<AppState> for Caller {
    type Rejection = ApiError;

    async fn from_request_parts(parts: &mut Parts, state: &AppState) -> Result<Self, ApiError> {
        if let Some(key) = key_from_cookies(&parts.headers) {
            match state.accounts.authenticate(&key).await {
                Ok(account) => {
                    return Ok(Self {
                        id: account.id,
                        is_guest: false,
                    });
                }
                Err(AccountError::Unauthorized) => {}
                Err(error) => return Err(error.into()),
            }
        }
        let guest = guest_of(&parts.headers, state).ok_or(ApiError::Unauthorized)?;
        Ok(Self {
            id: guest,
            is_guest: true,
        })
    }
}
