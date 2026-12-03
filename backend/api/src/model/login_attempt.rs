use uuid::Uuid;

use crate::constant::SocialProvider;

/// One social-login attempt as stored in `oauth_attempts`: hashes of the
/// two browser secrets, the rate-limit key, the settings it started under,
/// the page origin, and the visitor whose collection may be kept.
#[derive(Clone, Debug)]
pub struct LoginAttempt {
    stateHash: Vec<u8>,
    verifierHash: Vec<u8>,
    provider: SocialProvider,
    clientHash: Vec<u8>,
    configHash: Vec<u8>,
    origin: String,
    visitorId: Option<Uuid>,
}

impl LoginAttempt {
    pub fn new(stateHash: Vec<u8>, verifierHash: Vec<u8>, provider: SocialProvider, origin: String) -> Self {
        Self { stateHash, verifierHash, provider, clientHash: Vec::new(), configHash: Vec::new(), origin, visitorId: None }
    }

    /// The client (rate limit) and provider settings the attempt belongs to.
    pub fn bindClient(&mut self, clientHash: Vec<u8>, configHash: Vec<u8>) {
        self.clientHash = clientHash;
        self.configHash = configHash;
    }

    pub fn rememberVisitor(&mut self, visitorId: Option<Uuid>) {
        self.visitorId = visitorId;
    }

    pub fn getStateHash(&self) -> &[u8] {
        &self.stateHash
    }

    pub fn getVerifierHash(&self) -> &[u8] {
        &self.verifierHash
    }

    pub fn getProvider(&self) -> SocialProvider {
        self.provider
    }

    pub fn getClientHash(&self) -> &[u8] {
        &self.clientHash
    }

    pub fn getConfigHash(&self) -> &[u8] {
        &self.configHash
    }

    pub fn getOrigin(&self) -> &str {
        &self.origin
    }

    pub fn getVisitorId(&self) -> Option<Uuid> {
        self.visitorId
    }
}
