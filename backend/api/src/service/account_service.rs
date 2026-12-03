//! The signed-in member's account: `/auth/me`, the legal notice, the
//! profile and avatar, logout and withdrawal (as the Python `accounts.py`).

use axum::http::StatusCode;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};

use crate::constant::{AccountLimit, AccountText, AuthField, CallerKind, ErrorMessage, PolicyVersion, ProviderEndpoint, ResponseField};
use crate::error::{ApiError, ApiResult};
use crate::model::{DeletionForm, MemberProfile, ProfileForm, User};
use crate::repository::document_store::readOptionalText;
use crate::repository::{AccountRepository, SocialProviderClient};
use crate::service::account_erasure::eraseMember;
use crate::service::erasure_ledger::recordErasureLedger;
use crate::service::profile_rules::{checkProfileForm, normalizeNickname};
use crate::service::social_login_service::{SocialLoginService, convertOptionalAvatar};
use crate::service::stopPresence;
use crate::state::AppState;

pub struct AccountService<'state> {
    appState: &'state AppState,
}

impl<'state> AccountService<'state> {
    pub fn new(appState: &'state AppState) -> Self {
        Self { appState }
    }

    /// Members: `{kind, name, profile_ready, has_avatar, provider,
    /// profile_created}`; everyone else `{kind: "guest"}`.
    pub async fn describeCaller(&self, user: &User) -> ApiResult<Value> {
        if !user.isMember() {
            return Ok(json!({ ResponseField::Kind.getText(): CallerKind::Visitor.getText() }));
        }
        let memberProfile = self.loadProfile(user).await?;
        Ok(json!({
            ResponseField::Kind.getText(): CallerKind::Member.getText(),
            ResponseField::Name.getText(): memberProfile.getDisplayName(),
            ResponseField::ProfileReady.getText(): memberProfile.isProfileReady(),
            AuthField::HasAvatar.getText(): memberProfile.hasAvatar(),
            AuthField::Provider.getText(): memberProfile.getProvider(),
            AuthField::ProfileCreated.getText(): memberProfile.isProfileCreated(),
        }))
    }

    /// `{version, operator, contact, terms, privacy}` from `docs/`.
    pub async fn readLegalNotice(&self) -> ApiResult<Value> {
        let docsDirectory = self.appState.getAppConfig().getDocsDirectory();
        let termsText = readOptionalText(&docsDirectory.join(AccountText::TermsFile.getText())).await?;
        let privacyText = readOptionalText(&docsDirectory.join(AccountText::PrivacyFile.getText())).await?;
        Ok(json!({
            AuthField::Version.getText(): PolicyVersion::Current.getText(),
            AuthField::Operator.getText(): AccountText::Operator.getText(),
            AuthField::Contact.getText(): AccountText::Contact.getText(),
            AuthField::Terms.getText(): termsText.ok_or_else(ApiError::reportFailure)?,
            AuthField::Privacy.getText(): privacyText.ok_or_else(ApiError::reportFailure)?,
        }))
    }

    /// Saves nickname, consent (required unless already current) and photo.
    pub async fn saveProfile(&self, user: &User, profileForm: &ProfileForm) -> ApiResult<Value> {
        requireMember(user)?;
        let displayName = normalizeNickname(profileForm.getNickname()).map_err(ApiError::rejectInput)?;
        checkProfileForm(profileForm, !user.isProfileReady()).map_err(ApiError::rejectInput)?;
        let newAvatar = convertOptionalAvatar(profileForm.getPhoto().map(str::to_owned)).await?;
        let avatarChange = match (newAvatar, profileForm.wantsPhotoRemoved()) {
            (Some(avatar), _) => Some(Some(avatar)),
            (None, true) => Some(None),
            (None, false) => None,
        };
        self.accounts().saveProfile(user.getUserId(), &displayName, avatarChange).await?;
        Ok(json!({ ResponseField::Saved.getText(): true }))
    }

    /// The member's 256×256 JPEG, or 404.
    pub async fn readAvatar(&self, user: &User) -> ApiResult<Vec<u8>> {
        requireMember(user)?;
        let avatar = self.accounts().readAvatar(user.getUserId()).await?;
        avatar.ok_or(ApiError::reportMissing(ErrorMessage::AvatarMissing))
    }

    /// Ends the member's session and radar sharing; visitors just get ok.
    pub async fn logout(&self, user: &User, sessionHash: Option<&[u8]>) -> ApiResult<Value> {
        if let Some(sessionHash) = sessionHash.filter(|_| user.isMember()) {
            self.accounts().revokeSession(sessionHash).await?;
            stopPresence(self.appState, user.getUserId()).await?;
            self.appState.getProviderTokens().discardToken(sessionHash);
        }
        Ok(json!({ AuthField::Done.getText(): true }))
    }

    /// Withdrawal: confirmation checked, refused while work runs, access
    /// blocked at once, provider unlinked when its token is still held, and
    /// the data erased now (200) or by the maintenance task later (202).
    pub async fn deleteAccount(&self, user: &User, sessionHash: &[u8], deletionForm: &DeletionForm) -> ApiResult<(StatusCode, Value)> {
        requireMember(user)?;
        let memberProfile = self.loadProfile(user).await?;
        checkConfirmation(&memberProfile, deletionForm)?;
        if self.accounts().hasActiveWork(user.getUserId()).await? {
            return Err(ApiError::reportConflict(ErrorMessage::DeletionBlockedByWork));
        }
        recordErasureLedger(self.appState, user.getUserId(), memberProfile.getLegacyOwner()).await?;
        self.blockMember(&memberProfile, sessionHash).await?;
        let providerUnlinked = self.unlinkProvider(sessionHash).await;
        let erased = eraseMember(self.appState, user.getUserId()).await;
        if let Err(failure) = &erased {
            eprintln!("member erasure postponed: {:?}", failure.getErrorMessage());
        }
        Ok(describeDeletion(erased.is_ok(), providerUnlinked))
    }

    async fn blockMember(&self, memberProfile: &MemberProfile, sessionHash: &[u8]) -> ApiResult<()> {
        let ownerHash = memberProfile.getLegacyOwner().map(|owner| Sha256::digest(owner.as_bytes()).to_vec());
        let removedSessions = self.accounts().markDeleting(memberProfile.getUserId(), ownerHash).await?;
        for removedSession in removedSessions.iter().filter(|removed| removed.as_slice() != sessionHash) {
            self.appState.getProviderTokens().discardToken(removedSession);
        }
        stopPresence(self.appState, memberProfile.getUserId()).await
    }

    /// Revokes the provider token this session still holds (≤10 minutes).
    async fn unlinkProvider(&self, sessionHash: &[u8]) -> bool {
        let (provider, accessToken) = match self.appState.getProviderTokens().takeToken(sessionHash) {
            Some(heldToken) => heldToken,
            None => return false,
        };
        let providerSettings = match SocialLoginService::new(self.appState).loadSettings(provider).await {
            Ok(providerSettings) if providerSettings.isConfigured() => providerSettings,
            _ => return false,
        };
        let revokeEndpoint = self.appState.getAppConfig().getProviderEndpoint(provider, ProviderEndpoint::Revoke);
        SocialProviderClient::new(self.appState.getExternalClient()).revokeToken(&revokeEndpoint, &providerSettings, &accessToken).await
    }

    async fn loadProfile(&self, user: &User) -> ApiResult<MemberProfile> {
        let memberProfile = self.accounts().loadMemberProfile(user.getUserId()).await?;
        memberProfile.ok_or_else(ApiError::requireLogin)
    }

    fn accounts(&self) -> AccountRepository<'state> {
        AccountRepository::new(self.appState.getDatabasePool())
    }
}

fn requireMember(user: &User) -> ApiResult<()> {
    user.isMember().then_some(()).ok_or(ApiError::forbid(ErrorMessage::SocialMembersOnly))
}

/// The nickname when a profile exists, else `회원탈퇴`, plus the box ticked.
fn checkConfirmation(memberProfile: &MemberProfile, deletionForm: &DeletionForm) -> ApiResult<()> {
    if deletionForm.getConfirmation().chars().count() > AccountLimit::ConfirmationLongest.getCount() {
        return Err(ApiError::rejectInput(ErrorMessage::InputInvalid));
    }
    let expectedText = match memberProfile.isProfileCreated() {
        true => memberProfile.getDisplayName(),
        false => AccountText::DeletionWord.getText(),
    };
    let confirmed = deletionForm.isAcknowledged() && deletionForm.getConfirmation() == expectedText;
    confirmed.then_some(()).ok_or(ApiError::rejectInput(ErrorMessage::DeletionConfirmationMismatch))
}

fn describeDeletion(erased: bool, providerUnlinked: bool) -> (StatusCode, Value) {
    let (statusCode, message) = match erased {
        true => (StatusCode::OK, AccountText::DeletedMessage),
        false => (StatusCode::ACCEPTED, AccountText::DeletionPendingMessage),
    };
    (statusCode, json!({
        AuthField::Deleted.getText(): erased,
        AuthField::Pending.getText(): !erased,
        AuthField::ProviderUnlinked.getText(): providerUnlinked,
        ResponseField::Message.getText(): message.getText(),
    }))
}
