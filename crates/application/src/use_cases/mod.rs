//! Application use cases, one per file.

mod accounts;
mod admission;
mod calls;
mod guests;
mod metering;
mod plan_limits;
mod presence;
mod rooms;
mod speech_check;
mod voice_sample;
mod voices;

pub use accounts::{
    AccountError, AccountService, BetaSpots, Registration, SESSION_TTL_MS, SignedIn,
};
pub use admission::{
    AdmissionError, AdmissionService, JoinTicket, Knock, KnockOutcome, NetworkPeers,
};
pub use calls::CallEventsService;
pub use guests::{
    GUEST_CALL_MS, GUEST_TTL_MS, GuestError, GuestService, MAX_GUEST_AUDIO_BYTES, MAX_GUESTS,
    MAX_GUESTS_PER_NETWORK, MAX_RECORDINGS_PER_NETWORK_HOUR, MAX_RECORDINGS_PER_VISIT,
};
pub use metering::MeteringService;
pub use plan_limits::{Allowance, Capacity, LimitError, PlanCatalogue};
pub use presence::{PresenceService, PresenceSnapshot, RANKING_SIZE, RankedRoom};
pub use rooms::{RoomError, RoomService};
pub use voices::{
    VoiceError, VoiceService, account_clone_prefix, clone_name_prefix, guest_clone_prefix,
    is_usable_deployment,
};
