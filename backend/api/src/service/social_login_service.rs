//! Social login (Google, Kakao, Naver) with the Python API's flow:
//! `start` stores hashes of two browser secrets (10 minutes, once,
//! 30 live attempts per client); `complete` exchanges the code, reads only
//! the provider's account id, and signs a known identity in or hands out a
//! signup ticket; `register` creates the member (optionally keeping the
//! visitor's collection) once the terms are accepted.

use std::time::{Duration, Instant};

use axum::http::StatusCode;
use serde_json::{Map, Value, json};
use uuid::Uuid;

use crate::constant::{
    AccountLimit, AccountText, AuthField, ErrorMessage, ProviderEndpoint, ResponseField, SOCIAL_PROVIDERS, SocialProvider,
};
use crate::error::{ApiError, ApiResult};
use crate::model::{LoginAttempt, LoginFinishForm, ProviderSettings, RegistrationForm, SignupCancelForm, SignupTicket};
use crate::repository::document_store::readJsonObject;
use crate::repository::{AccountRepository, IdentityOutcome, SocialProviderClient};
use crate::service::profile_rules::{checkProfileForm, convertAvatar, normalizeNickname};
use crate::service::provider_rules::{
    buildAuthorizeUrl, describeCallbackOrigin, parseProviderSettings, readAccessToken, readProviderSubject,
};
use crate::service::token_service::{createUrlSafeSecret, hashSecret, isUrlSafeSecret, issueMemberToken, signClientAddress};
use crate::state::AppState;

pub struct SocialLoginService<'state> {
    appState: &'state AppState,
}

impl<'state> SocialLoginService<'state> {
    pub fn new(appState: &'state AppState) -> Self {
        Self { appState }
    }

    /// `{google|kakao|naver: {enabled, callback_url}}`.
    pub async fn listProviders(&self) -> ApiResult<Value> {
        let mut providerList = Map::new();
        for provider in SOCIAL_PROVIDERS {
            let providerSettings = self.loadSettings(provider).await?;
            providerList.insert(provider.getText().to_owned(), json!({
                AuthField::Enabled.getText(): providerSettings.isConfigured(),
                AuthField::CallbackUrl.getText(): providerSettings.getCallbackUrl(),
            }));
        }
        Ok(Value::Object(providerList))
    }

    /// `{authorize_url, state, verifier}` for a login from the callback's
    /// own origin; `visitorId` is the visitor calling, if any.
    pub async fn startLogin(&self, providerText: &str, origin: &str, clientAddress: &str, visitorId: Option<Uuid>) -> ApiResult<Value> {
        let providerSettings = self.loadConfiguredSettings(providerText, ErrorMessage::SocialLoginNotReady).await?;
        if describeCallbackOrigin(providerSettings.getCallbackUrl()).as_deref() != Some(origin) {
            return Err(ApiError::rejectUpload(ErrorMessage::PublicWebRequired));
        }
        let (stateSecret, verifierSecret) = (createUrlSafeSecret(), createUrlSafeSecret());
        let mut loginAttempt = LoginAttempt::new(hashSecret(&stateSecret), hashSecret(&verifierSecret), providerSettings.getProvider(), origin.to_owned());
        loginAttempt.bindClient(signClientAddress(self.appState.getAppConfig().getAccessKey(), clientAddress), providerSettings.getConfigHash());
        loginAttempt.rememberVisitor(visitorId);
        self.recordAttempt(&loginAttempt).await?;
        self.describeAuthorization(&providerSettings, stateSecret, verifierSecret)
    }

    /// Stores the attempt; 429 past 30 live attempts of this client.
    async fn recordAttempt(&self, loginAttempt: &LoginAttempt) -> ApiResult<()> {
        if !self.accounts().recordLoginAttempt(loginAttempt).await? {
            return Err(ApiError::throttle(ErrorMessage::LoginRateLimited));
        }
        Ok(())
    }

    fn describeAuthorization(&self, providerSettings: &ProviderSettings, stateSecret: String, verifierSecret: String) -> ApiResult<Value> {
        let authorizeEndpoint = self.appState.getAppConfig().getProviderEndpoint(providerSettings.getProvider(), ProviderEndpoint::Authorize);
        Ok(json!({
            AuthField::AuthorizeUrl.getText(): buildAuthorizeUrl(&authorizeEndpoint, providerSettings, &stateSecret),
            AuthField::State.getText(): stateSecret,
            AuthField::Verifier.getText(): verifierSecret,
        }))
    }

    /// Consumes the attempt, asks the provider who signed in, then signs a
    /// known identity in (`{token, guest_promoted}`) or returns a signup
    /// ticket (`{signup_token, expires_in}`).
    pub async fn completeLogin(&self, providerText: &str, finishForm: &LoginFinishForm, origin: &str) -> ApiResult<Value> {
        checkFinishForm(finishForm)?;
        let providerSettings = self.loadConfiguredSettings(providerText, ErrorMessage::SocialLoginPreparing).await?;
        let visitorId = self.consumeAttempt(&providerSettings, finishForm, origin).await?;
        let (subject, accessToken) = self.identifyProviderAccount(&providerSettings, finishForm).await
            .ok_or(ApiError::new(StatusCode::BAD_GATEWAY, ErrorMessage::SocialLoginFailed))?;
        let provider = providerSettings.getProvider();
        if self.accounts().findIdentityUser(provider.getText(), &subject).await?.is_some() {
            return Ok(self.signIdentityIn(provider, &subject, None, (accessToken, None)).await?.0);
        }
        let mut signupTicket = SignupTicket::new(provider, subject, accessToken, origin.to_owned(), providerSettings.getConfigHash(), describeTicketExpiry());
        signupTicket.rememberVisitor(visitorId);
        let ticketSecret = self.appState.getSignupTickets().storeTicket(signupTicket).map_err(ApiError::reportBusy)?;
        Ok(json!({ AuthField::SignupToken.getText(): ticketSecret, AuthField::ExpiresIn.getText(): AccountLimit::SignupSeconds.getValue() }))
    }

    /// Uses up the attempt (400 when unknown, used, expired, from another
    /// origin or under other settings); returns its visitor.
    async fn consumeAttempt(&self, providerSettings: &ProviderSettings, finishForm: &LoginFinishForm, origin: &str) -> ApiResult<Option<Uuid>> {
        let mut loginAttempt = LoginAttempt::new(hashSecret(finishForm.getState()), hashSecret(finishForm.getVerifier()), providerSettings.getProvider(), origin.to_owned());
        loginAttempt.bindClient(Vec::new(), providerSettings.getConfigHash());
        let consumed = self.accounts().consumeLoginAttempt(&loginAttempt).await?;
        consumed.ok_or(ApiError::rejectUpload(ErrorMessage::LoginAttemptExpired))
    }

    /// Creates the member for a signup ticket with the given profile.
    pub async fn registerMember(&self, registrationForm: &RegistrationForm, origin: &str) -> ApiResult<Value> {
        let ticketSecret = registrationForm.getSignupToken();
        let (displayName, avatar) = self.prepareRegistration(registrationForm, origin).await?;
        let signupTicket = self.confirmTicket(ticketSecret, origin).await?;
        let keptVisitor = signupTicket.getVisitorId().filter(|_| registrationForm.wantsToKeepVisitor());
        let tokenSource = (signupTicket.getAccessToken().to_owned(), Some(signupTicket.getExpiresAt()));
        let (signedIn, userId) = self.signIdentityIn(signupTicket.getProvider(), signupTicket.getSubject(), keptVisitor, tokenSource).await?;
        self.accounts().saveFirstProfile(userId, &displayName, avatar).await?;
        self.appState.getSignupTickets().removeTicket(ticketSecret, origin);
        Ok(signedIn)
    }

    /// Ticket still live, consent, nickname and photo checked: the name
    /// and the stored avatar.
    async fn prepareRegistration(&self, registrationForm: &RegistrationForm, origin: &str) -> ApiResult<(String, Option<Vec<u8>>)> {
        let ticketSecret = registrationForm.getSignupToken();
        if !isUrlSafeSecret(ticketSecret) {
            return Err(ApiError::rejectInput(ErrorMessage::InputInvalid));
        }
        self.appState.getSignupTickets().findTicket(ticketSecret, origin).ok_or(ApiError::rejectUpload(ErrorMessage::SignupExpired))?;
        let profileForm = registrationForm.describeProfile();
        checkProfileForm(&profileForm, true).map_err(ApiError::rejectInput)?;
        let displayName = normalizeNickname(profileForm.getNickname()).map_err(ApiError::rejectInput)?;
        Ok((displayName, convertOptionalAvatar(profileForm.getPhoto().map(str::to_owned)).await?))
    }

    /// Drops the ticket when it was started from this origin.
    pub fn cancelSignup(&self, cancelForm: &SignupCancelForm, origin: &str) -> ApiResult<Value> {
        if !isUrlSafeSecret(cancelForm.getSignupToken()) {
            return Err(ApiError::rejectInput(ErrorMessage::InputInvalid));
        }
        self.appState.getSignupTickets().removeTicket(cancelForm.getSignupToken(), origin);
        Ok(json!({ AuthField::Cancelled.getText(): true }))
    }

    /// The provider's settings (404 for an unknown provider, 503 when the
    /// settings file is unreadable or the callback is invalid).
    pub async fn loadSettings(&self, provider: SocialProvider) -> ApiResult<ProviderSettings> {
        let appConfig = self.appState.getAppConfig();
        let settingsPath = appConfig.getDataDirectory().join(AccountText::AuthSettingsFile.getText());
        let unreadable = ApiError::reportBusy(ErrorMessage::LoginSettingsInvalid);
        let fileValues = readJsonObject(&settingsPath).await.map_err(|_| unreadable)?;
        let readsEnvironment = appConfig.readsProviderEnvironment();
        let readOverride = move |settingName: &str| readsEnvironment.then(|| std::env::var(settingName).ok()).flatten();
        parseProviderSettings(provider, &fileValues, &readOverride).map_err(ApiError::reportBusy)
    }

    async fn loadConfiguredSettings(&self, providerText: &str, notReadyMessage: ErrorMessage) -> ApiResult<ProviderSettings> {
        let provider = SocialProvider::parseText(providerText).ok_or(ApiError::reportMissing(ErrorMessage::ProviderUnsupported))?;
        let providerSettings = self.loadSettings(provider).await?;
        if !providerSettings.isConfigured() {
            return Err(ApiError::reportBusy(notReadyMessage));
        }
        Ok(providerSettings)
    }

    /// The ticket again (it may have expired meanwhile) under unchanged
    /// provider settings.
    async fn confirmTicket(&self, ticketSecret: &str, origin: &str) -> ApiResult<SignupTicket> {
        let signupTicket = self.appState.getSignupTickets().findTicket(ticketSecret, origin)
            .ok_or(ApiError::rejectUpload(ErrorMessage::SignupExpired))?;
        let providerSettings = self.loadSettings(signupTicket.getProvider()).await?;
        if providerSettings.getConfigHash() != signupTicket.getConfigHash() {
            return Err(ApiError::rejectUpload(ErrorMessage::LoginSettingsChanged));
        }
        Ok(signupTicket)
    }

    /// The provider account id and access token for the login's code.
    async fn identifyProviderAccount(&self, providerSettings: &ProviderSettings, finishForm: &LoginFinishForm) -> Option<(String, String)> {
        let appConfig = self.appState.getAppConfig();
        let provider = providerSettings.getProvider();
        let providerClient = SocialProviderClient::new(self.appState.getExternalClient());
        let tokenEndpoint = appConfig.getProviderEndpoint(provider, ProviderEndpoint::Token);
        let tokenAnswer = providerClient.exchangeCode(&tokenEndpoint, providerSettings, finishForm.getCode(), finishForm.getState()).await?;
        let accessToken = readAccessToken(&tokenAnswer)?;
        let profileAnswer = providerClient.fetchProfile(&appConfig.getProviderEndpoint(provider, ProviderEndpoint::Profile), &accessToken).await?;
        Some((readProviderSubject(provider, &profileAnswer)?, accessToken))
    }

    /// A new session for the identity; the provider token is kept briefly
    /// (until `latestExpiry` at most) so withdrawal can unlink.
    async fn signIdentityIn(&self, provider: SocialProvider, subject: &str, visitorId: Option<Uuid>, (accessToken, latestExpiry): (String, Option<Instant>)) -> ApiResult<(Value, Uuid)> {
        let sessionToken = issueMemberToken();
        let sessionHash = hashSecret(&sessionToken);
        let outcome = self.accounts().completeIdentity(provider.getText(), subject, visitorId, &sessionHash).await?;
        let (userId, promoted) = match outcome {
            IdentityOutcome::Deleting => return Err(ApiError::reportConflict(ErrorMessage::MemberDeleting)),
            IdentityOutcome::SignedIn(userId, promoted) => (userId, promoted),
        };
        self.appState.getProviderTokens().rememberToken(sessionHash, provider, accessToken, latestExpiry);
        Ok((json!({ ResponseField::Token.getText(): sessionToken, AuthField::GuestPromoted.getText(): promoted }), userId))
    }

    fn accounts(&self) -> AccountRepository<'state> {
        AccountRepository::new(self.appState.getDatabasePool())
    }
}

/// State and verifier 32–128 characters, code 1–2048 (else 422).
fn checkFinishForm(finishForm: &LoginFinishForm) -> ApiResult<()> {
    let secretRange = AccountLimit::StateShortest.getCount()..=AccountLimit::StateLongest.getCount();
    let wellFormed = secretRange.contains(&finishForm.getState().chars().count())
        && secretRange.contains(&finishForm.getVerifier().chars().count())
        && (1..=AccountLimit::CodeLongest.getCount()).contains(&finishForm.getCode().chars().count());
    wellFormed.then_some(()).ok_or(ApiError::rejectInput(ErrorMessage::InputInvalid))
}

fn describeTicketExpiry() -> Instant {
    Instant::now() + Duration::from_secs(AccountLimit::SignupSeconds.getValue() as u64)
}

/// The stored avatar for an optional base64 photo (decoded off the
/// async workers).
pub async fn convertOptionalAvatar(encodedPhoto: Option<String>) -> ApiResult<Option<Vec<u8>>> {
    let encodedPhoto = match encodedPhoto {
        Some(encodedPhoto) => encodedPhoto,
        None => return Ok(None),
    };
    let converted = tokio::task::spawn_blocking(move || convertAvatar(&encodedPhoto)).await.map_err(|_| ApiError::reportFailure())?;
    converted.map(Some).map_err(ApiError::rejectInput)
}
