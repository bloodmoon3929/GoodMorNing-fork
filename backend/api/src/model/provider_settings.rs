use serde_json::json;
use sha2::{Digest, Sha256};

use crate::constant::{AuthField, ProviderField, SocialProvider};

/// One provider's login settings (`data/auth.local.json` or environment).
/// Deliberately not `Debug`: the client secret must never reach a log.
#[derive(Clone)]
pub struct ProviderSettings {
    provider: SocialProvider,
    clientId: String,
    clientSecret: String,
    callbackUrl: String,
}

impl ProviderSettings {
    pub fn new(provider: SocialProvider, clientId: String, clientSecret: String, callbackUrl: String) -> Self {
        Self { provider, clientId, clientSecret, callbackUrl }
    }

    pub fn getProvider(&self) -> SocialProvider {
        self.provider
    }

    pub fn getClientId(&self) -> &str {
        &self.clientId
    }

    pub fn getClientSecret(&self) -> &str {
        &self.clientSecret
    }

    pub fn getCallbackUrl(&self) -> &str {
        &self.callbackUrl
    }

    /// Both the client id and secret are set.
    pub fn isConfigured(&self) -> bool {
        !self.clientId.is_empty() && !self.clientSecret.is_empty()
    }

    /// SHA-256 of the settings: an attempt started under other settings
    /// cannot be completed.
    pub fn getConfigHash(&self) -> Vec<u8> {
        let canonical = json!({
            ProviderField::ClientId.getText(): self.clientId,
            ProviderField::ClientSecret.getText(): self.clientSecret,
            AuthField::CallbackUrl.getText(): self.callbackUrl,
            AuthField::Provider.getText(): self.provider.getText(),
        });
        Sha256::digest(canonical.to_string().as_bytes()).to_vec()
    }
}
