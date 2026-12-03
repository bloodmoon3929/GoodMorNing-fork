use uuid::Uuid;

/// A signed-in member with a finished profile, as the collectors and radar
/// routes need it: the user and the session (SHA-256 of the bearer token)
/// the radar lease is bound to.
#[derive(Clone, Debug)]
pub struct Member {
    userId: Uuid,
    sessionHash: Vec<u8>,
}

impl Member {
    pub fn new(userId: Uuid, sessionHash: Vec<u8>) -> Self {
        Self { userId, sessionHash }
    }

    pub fn getUserId(&self) -> Uuid {
        self.userId
    }

    pub fn getSessionHash(&self) -> &[u8] {
        &self.sessionHash
    }
}
