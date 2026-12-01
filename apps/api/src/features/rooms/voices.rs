//! Voice recording: a few seconds of speech become a voice clone, and the recording is
//! kept with the account to be cloned again later (ADR 0015), or a guest's for their visit.

use axum::Json;
use axum::body::Bytes;
use axum::extract::{Path, State};
use axum::http::{HeaderMap, StatusCode, header};
use diceri_application::ports::VoiceSample;

use super::dto::VoiceResponse;
use super::handlers::parse_room_code;
use diceri_application::use_cases::VoiceService;

use crate::features::Caller;
use crate::{ApiError, AppState};

/// Upload limit for a recording (the use case enforces the real bounds).
pub(crate) const MAX_UPLOAD_BYTES: usize = 6 * 1024 * 1024;

/// The voice service for `caller`: a guest's voice is kept only for their visit, and only
/// while it lasts (ADR 0019).
fn voice_service(state: &AppState, caller: Caller) -> Result<VoiceService, ApiError> {
    let voices = if caller.is_guest {
        state.guests.voices()
    } else {
        state.voices.clone()
    };
    voices.ok_or(ApiError::Unavailable("voice cloning not configured"))
}

pub(crate) async fn record_voice(
    State(state): State<AppState>,
    caller: Caller,
    Path(code): Path<String>,
    headers: HeaderMap,
    body: Bytes,
) -> Result<(StatusCode, Json<VoiceResponse>), ApiError> {
    let voices = voice_service(&state, caller)?;
    let content_type = headers
        .get(header::CONTENT_TYPE)
        .and_then(|value| value.to_str().ok())
        .filter(|value| value.starts_with("audio/"))
        .ok_or_else(|| ApiError::Validation("Content-Type must be an audio type".to_owned()))?
        .to_owned();
    let code = parse_room_code(&code)?;
    let bytes = body.len();
    // Each recording costs speech recognition and a clone: a visit records only a few, and
    // its space is held only once the upload looks like one.
    if caller.is_guest {
        state
            .guests
            .note_recording(&caller.id, bytes)
            .map_err(|error| ApiError::TooManyRequests(error.to_string()))?;
    }
    let sample = VoiceSample {
        bytes: body.to_vec(),
        content_type,
    };
    let recorded = voices.record_for(&code, &caller.id, sample).await;
    let voice = match recorded {
        Ok(voice) => voice,
        Err(error) => {
            if caller.is_guest {
                state.guests.not_recorded(&caller.id, bytes);
            }
            return Err(error.into());
        }
    };
    // A visit that ended while this recording ran: its voice must not outlive it.
    if caller.is_guest && !state.guests.is_live(&caller.id) {
        state.guests.forget(&caller.id);
        return Err(ApiError::Unauthorized);
    }
    if caller.is_guest {
        state.guests.recorded(&caller.id, bytes).await;
    }
    tracing::info!(caller_id = %caller.id, "voice recorded");
    Ok((
        StatusCode::CREATED,
        Json(VoiceResponse { voice_id: voice.0 }),
    ))
}

/// Clones the caller's kept recording for this room: no need to record again (a guest's
/// is kept for their visit, so a reload reuses it).
pub(crate) async fn reuse_voice(
    State(state): State<AppState>,
    caller: Caller,
    Path(code): Path<String>,
) -> Result<(StatusCode, Json<VoiceResponse>), ApiError> {
    let voice = voice_service(&state, caller)?
        .clone_saved(&parse_room_code(&code)?, &caller.id)
        .await?;
    tracing::info!(caller_id = %caller.id, "kept voice cloned");
    Ok((
        StatusCode::CREATED,
        Json(VoiceResponse { voice_id: voice.0 }),
    ))
}
