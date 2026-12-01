//! HTTP features. One folder per feature: `routes`, `handlers`, `dto`.

mod accounts;

pub(crate) use accounts::SignupNetworks;
mod capabilities;
pub(crate) mod health;
pub(crate) mod media_events;
mod presence;
pub(crate) mod rooms;

use axum::Router;

pub(crate) use accounts::{Caller, CurrentAccount};
pub use media_events::MediaEvents;
pub(crate) use rooms::ACCESS_KEY_HEADER;

use crate::AppState;

/// Versioned API routes mounted under `/api/v1`.
pub(crate) fn api_routes() -> Router<AppState> {
    Router::new()
        .merge(accounts::routes())
        .merge(capabilities::routes())
        .merge(rooms::routes())
        .merge(presence::routes())
        // Own fallback so unknown API paths never inherit the SPA shell.
        .fallback(|| async { crate::error::ApiError::NotFound })
}
