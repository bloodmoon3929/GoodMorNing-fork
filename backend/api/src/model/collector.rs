use uuid::Uuid;

/// Another collector as other members see them: the public id used in
/// URLs and the nickname, never the internal user id.
#[derive(Clone, Debug)]
pub struct Collector {
    userId: Uuid,
    publicId: Uuid,
    displayName: String,
}

impl Collector {
    pub fn new(userId: Uuid, publicId: Uuid, displayName: String) -> Self {
        Self { userId, publicId, displayName }
    }

    pub fn getUserId(&self) -> Uuid {
        self.userId
    }

    pub fn getPublicId(&self) -> Uuid {
        self.publicId
    }

    pub fn getDisplayName(&self) -> &str {
        &self.displayName
    }
}
