use uuid::Uuid;

/// What `/auth/me`, the profile and withdrawal need to know about a member.
#[derive(Clone, Debug)]
pub struct MemberProfile {
    userId: Uuid,
    displayName: String,
    profileCreated: bool,
    policyAccepted: bool,
    hasAvatar: bool,
    provider: Option<String>,
    legacyOwner: Option<String>,
}

impl MemberProfile {
    pub fn new(userId: Uuid, displayName: String, profileCreated: bool, policyAccepted: bool, hasAvatar: bool) -> Self {
        Self { userId, displayName, profileCreated, policyAccepted, hasAvatar, provider: None, legacyOwner: None }
    }

    /// The provider of the member's (first) social identity.
    pub fn linkProvider(&mut self, provider: Option<String>) {
        self.provider = provider;
    }

    /// The visitor owner string this member grew from, if any.
    pub fn linkLegacyOwner(&mut self, legacyOwner: Option<String>) {
        self.legacyOwner = legacyOwner;
    }

    pub fn getUserId(&self) -> Uuid {
        self.userId
    }

    pub fn getDisplayName(&self) -> &str {
        &self.displayName
    }

    /// The profile was saved once (`profile_ready` as stored).
    pub fn isProfileCreated(&self) -> bool {
        self.profileCreated
    }

    /// Saved and the current terms and privacy notice accepted.
    pub fn isProfileReady(&self) -> bool {
        self.profileCreated && self.policyAccepted
    }

    pub fn hasAvatar(&self) -> bool {
        self.hasAvatar
    }

    pub fn getProvider(&self) -> Option<&str> {
        self.provider.as_deref()
    }

    pub fn getLegacyOwner(&self) -> Option<&str> {
        self.legacyOwner.as_deref()
    }
}
