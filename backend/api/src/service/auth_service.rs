//! Who is calling: turns the `Authorization` header into a `User`, and
//! hands out visitor tokens.

use chrono::Utc;
use uuid::Uuid;

use crate::constant::{CallerKind, ErrorMessage, ResponseField, TokenPart};
use crate::error::{ApiError, ApiResult};
use crate::model::{Member, User};
use crate::repository::UserRepository;
use crate::service::token_service::{hashSecret, isMemberToken, issueVisitorToken, verifyVisitorToken};
use crate::state::AppState;

pub struct AuthService<'state> {
    appState: &'state AppState,
}

impl<'state> AuthService<'state> {
    pub fn new(appState: &'state AppState) -> Self {
        Self { appState }
    }

    /// The caller for a `Bearer …` header, or 401.
    pub async fn identifyCaller(&self, authorizationHeader: Option<&str>) -> ApiResult<User> {
        let bearerToken = readBearerToken(authorizationHeader).ok_or_else(ApiError::requireLogin)?;
        if isMemberToken(bearerToken) {
            return self.findMember(bearerToken).await;
        }
        self.findVisitor(bearerToken).await
    }

    /// A member with a finished profile (collectors, radar): 401 without a
    /// valid token, 403 `deniedMessage` for visitors, 428 for an unfinished
    /// profile. The session hash binds radar leases to this login.
    pub async fn identifyMember(&self, authorizationHeader: Option<&str>, deniedMessage: ErrorMessage) -> ApiResult<Member> {
        let caller = self.identifyCaller(authorizationHeader).await?;
        if !caller.isMember() {
            return Err(ApiError::forbid(deniedMessage));
        }
        if !caller.isProfileReady() {
            return Err(ApiError::requireProfile());
        }
        let bearerToken = readBearerToken(authorizationHeader).unwrap_or_default();
        Ok(Member::new(caller.getUserId(), hashSecret(bearerToken)))
    }

    /// The member a bearer token belongs to, if it is a live member session.
    pub async fn findSessionOwner(&self, authorizationHeader: Option<&str>) -> ApiResult<Option<Uuid>> {
        let memberToken = readBearerToken(authorizationHeader).filter(|token| isMemberToken(token));
        if let Some(memberToken) = memberToken {
            let userRepository = UserRepository::new(self.appState.getDatabasePool());
            return Ok(userRepository.findSessionUser(&hashSecret(memberToken)).await?);
        }
        Ok(None)
    }

    /// A fresh visitor: a signed token whose owner row is created now.
    pub async fn createVisitor(&self) -> ApiResult<String> {
        let visitorIdentifier = Uuid::new_v4().simple().to_string();
        let accessKey = self.appState.getAppConfig().getAccessKey();
        let visitorToken = issueVisitorToken(accessKey, &visitorIdentifier, Utc::now().timestamp());
        self.findVisitor(&visitorToken).await?;
        Ok(visitorToken)
    }

    async fn findMember(&self, memberToken: &str) -> ApiResult<User> {
        let userRepository = UserRepository::new(self.appState.getDatabasePool());
        let member = userRepository.findMemberBySessionHash(&hashSecret(memberToken)).await?;
        member.ok_or_else(ApiError::requireLogin)
    }

    async fn findVisitor(&self, visitorToken: &str) -> ApiResult<User> {
        let accessKey = self.appState.getAppConfig().getAccessKey();
        let legacyOwner = verifyVisitorToken(accessKey, visitorToken, Utc::now().timestamp())
            .ok_or_else(ApiError::requireLogin)?;
        let userRepository = UserRepository::new(self.appState.getDatabasePool());
        if userRepository.isVisitorRetired(&hashSecret(&legacyOwner)).await? {
            return Err(ApiError::requireLogin());
        }
        let visitor = userRepository.findOrCreateVisitor(&legacyOwner).await?;
        visitor.ok_or_else(ApiError::requireLogin)
    }
}

fn readBearerToken(authorizationHeader: Option<&str>) -> Option<&str> {
    authorizationHeader.and_then(|header| header.strip_prefix(TokenPart::BearerPrefix.getText()))
}

/// What `/auth/me` says about the caller.
pub fn describeCaller(user: &User) -> serde_json::Value {
    if user.getCallerKind() == CallerKind::Member {
        return serde_json::json!({
            ResponseField::Kind.getText(): CallerKind::Member.getText(),
            ResponseField::ProfileReady.getText(): user.isProfileReady(),
        });
    }
    serde_json::json!({ ResponseField::Kind.getText(): CallerKind::Visitor.getText() })
}
