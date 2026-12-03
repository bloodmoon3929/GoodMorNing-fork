use std::time::Instant;

use uuid::Uuid;

use crate::constant::SocialProvider;

/// A login by an identity that has no account yet. It lives only in memory
/// until the collector agrees to the terms and registers (or 10 minutes
/// pass). Not `Debug`: it holds the provider's access token.
#[derive(Clone)]
pub struct SignupTicket {
    provider: SocialProvider,
    subject: String,
    accessToken: String,
    visitorId: Option<Uuid>,
    origin: String,
    configHash: Vec<u8>,
    expiresAt: Instant,
}

impl SignupTicket {
    pub fn new(provider: SocialProvider, subject: String, accessToken: String, origin: String, configHash: Vec<u8>, expiresAt: Instant) -> Self {
        Self { provider, subject, accessToken, visitorId: None, origin, configHash, expiresAt }
    }

    /// The visitor who started the login, whose collection may be kept.
    pub fn rememberVisitor(&mut self, visitorId: Option<Uuid>) {
        self.visitorId = visitorId;
    }

    pub fn getProvider(&self) -> SocialProvider {
        self.provider
    }

    pub fn getSubject(&self) -> &str {
        &self.subject
    }

    pub fn getAccessToken(&self) -> &str {
        &self.accessToken
    }

    pub fn getVisitorId(&self) -> Option<Uuid> {
        self.visitorId
    }

    pub fn getOrigin(&self) -> &str {
        &self.origin
    }

    pub fn getConfigHash(&self) -> &[u8] {
        &self.configHash
    }

    pub fn getExpiresAt(&self) -> Instant {
        self.expiresAt
    }

    pub fn isExpired(&self, now: Instant) -> bool {
        self.expiresAt <= now
    }
}
