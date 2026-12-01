//! Asking to join a room (or, in an open room, joining it).

use diceri_domain::{AccessKey, AccountId, JoinRequest, ParticipantProfile, Room, RoomCode};

use super::{AdmissionError, AdmissionService, Knock, ensure_voice_belongs};

/// The other guests of the caller's network, asked for at the moment the request is added:
/// a list made earlier could miss one who arrived meanwhile.
pub type NetworkPeers = Box<dyn Fn() -> Vec<AccountId> + Send>;

impl AdmissionService {
    pub async fn knock(
        &self,
        code: &RoomCode,
        account: &AccountId,
        profile: ParticipantProfile,
    ) -> Result<Knock, AdmissionError> {
        self.knock_among(code, account, profile, Box::new(Vec::new))
            .await
    }

    /// `knock` for a guest whose network's other guests are `peers`: one network waits
    /// with only a few requests in a room (`Room::MAX_PENDING_PER_NETWORK`).
    pub async fn knock_among(
        &self,
        code: &RoomCode,
        account: &AccountId,
        profile: ParticipantProfile,
        peers: NetworkPeers,
    ) -> Result<Knock, AdmissionError> {
        let room = self.load(code).await?;
        room.ensure_open()?;
        ensure_voice_belongs(&room, account, &profile)?;
        // Said before waiting for the host, not after being let in.
        self.ensure_space(&room, account).await?;
        let request_id = self.ids.request_id();
        let key = AccessKey::from_random_bytes(self.random.random_128());
        let request = JoinRequest::new(request_id, *account, profile, key.clone());
        let knock = move |room: &mut Room| {
            room.ensure_open()?;
            room.knock_among(request, &peers())
        };
        self.rooms.modify(&room.id, Box::new(knock)).await?;
        Ok(Knock { request_id, key })
    }
}
