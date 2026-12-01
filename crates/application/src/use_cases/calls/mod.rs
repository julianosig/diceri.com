//! Who stays in a call: acting on the media server's reports (ADR 0018) and the shared
//! rule for who to remove.

mod events;
pub(crate) mod membership;

pub use events::CallEventsService;
