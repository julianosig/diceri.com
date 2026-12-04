//! Building the metering service: its stores, limits and media server.

use std::sync::Arc;

use diceri_domain::Username;

use super::MeteringService;
use crate::ports::{
    AccountRepository, Clock, MediaPresence, MediaRoomCloser, RoomRepository, UsageRepository,
};
use crate::use_cases::plan_limits::{Capacity, PlanCatalogue};

impl MeteringService {
    #[must_use]
    pub fn new(
        rooms: Arc<dyn RoomRepository>,
        accounts: Arc<dyn AccountRepository>,
        usage: Arc<dyn UsageRepository>,
        clock: Arc<dyn Clock>,
        plans: PlanCatalogue,
        capacity: Capacity,
    ) -> Self {
        Self {
            rooms,
            accounts,
            usage,
            clock,
            plans,
            capacity,
            media: None,
            calls: Arc::default(),
            unlimited: Arc::default(),
        }
    }

    /// Lets these accounts' calls run without a time limit: the operator's own test
    /// accounts. Their minutes are still counted, and the service's month still ends them.
    #[must_use]
    pub fn with_unlimited(mut self, accounts: impl IntoIterator<Item = Username>) -> Self {
        self.unlimited = Arc::new(accounts.into_iter().collect());
        self
    }

    /// Meters with the media server: who is in each call, and closing calls at a limit.
    /// Without it nothing is metered (nobody can tell who is in a call).
    #[must_use]
    pub fn with_media(
        mut self,
        presence: Arc<dyn MediaPresence>,
        closer: Arc<dyn MediaRoomCloser>,
    ) -> Self {
        self.media = Some((presence, closer));
        self
    }

    /// Applies the configured plan limits and shared capacity.
    #[must_use]
    pub fn with_limits(mut self, plans: PlanCatalogue, capacity: Capacity) -> Self {
        self.plans = plans;
        self.capacity = capacity;
        self
    }

    /// Uses other account and usage stores (the durable ones), keeping the rooms.
    #[must_use]
    pub fn with_stores(
        mut self,
        accounts: Arc<dyn AccountRepository>,
        usage: Arc<dyn UsageRepository>,
    ) -> Self {
        self.accounts = accounts;
        self.usage = usage;
        self
    }
}
