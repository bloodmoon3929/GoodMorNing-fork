//! Request extractors that identify the caller before a handler runs.

use axum::extract::FromRequestParts;
use axum::http::header::AUTHORIZATION;
use axum::http::request::Parts;

use crate::constant::ErrorMessage;
use crate::error::ApiError;
use crate::model::{Member, User};
use crate::service::AuthService;
use crate::state::AppState;

/// Any signed-in caller (visitor or member), even with an unfinished profile.
pub struct SignedInCaller {
    user: User,
}

/// A caller allowed to use `/api`: visitors, and members whose profile and
/// current terms are done (otherwise 428, as the Python API answers).
pub struct ReadyCaller {
    user: User,
}

impl SignedInCaller {
    pub fn getUser(&self) -> &User {
        &self.user
    }
}

impl ReadyCaller {
    pub fn getUser(&self) -> &User {
        &self.user
    }
}

impl FromRequestParts<AppState> for SignedInCaller {
    type Rejection = ApiError;

    async fn from_request_parts(requestParts: &mut Parts, appState: &AppState) -> Result<Self, Self::Rejection> {
        let user = identifyFromHeaders(requestParts, appState).await?;
        Ok(Self { user })
    }
}

impl FromRequestParts<AppState> for ReadyCaller {
    type Rejection = ApiError;

    async fn from_request_parts(requestParts: &mut Parts, appState: &AppState) -> Result<Self, Self::Rejection> {
        let user = identifyFromHeaders(requestParts, appState).await?;
        if user.isMember() && !user.isProfileReady() {
            return Err(ApiError::requireProfile());
        }
        Ok(Self { user })
    }
}

/// A member with a finished profile, for `/api/collectors/*` (and the
/// radar's collector list). Visitors get 403 with the collectors message.
pub struct CollectorMember {
    member: Member,
}

/// A member with a finished profile, for `/api/nearby/*`. Visitors get 403
/// with the radar message.
pub struct RadarMember {
    member: Member,
}

impl CollectorMember {
    pub fn getMember(&self) -> &Member {
        &self.member
    }
}

impl RadarMember {
    pub fn getMember(&self) -> &Member {
        &self.member
    }
}

impl FromRequestParts<AppState> for CollectorMember {
    type Rejection = ApiError;

    async fn from_request_parts(requestParts: &mut Parts, appState: &AppState) -> Result<Self, Self::Rejection> {
        let member = identifyMember(requestParts, appState, ErrorMessage::CollectorsMembersOnly).await?;
        Ok(Self { member })
    }
}

impl FromRequestParts<AppState> for RadarMember {
    type Rejection = ApiError;

    async fn from_request_parts(requestParts: &mut Parts, appState: &AppState) -> Result<Self, Self::Rejection> {
        let member = identifyMember(requestParts, appState, ErrorMessage::RadarMembersOnly).await?;
        Ok(Self { member })
    }
}

async fn identifyMember(requestParts: &Parts, appState: &AppState, deniedMessage: ErrorMessage) -> Result<Member, ApiError> {
    let authorizationHeader = requestParts.headers.get(AUTHORIZATION).and_then(|value| value.to_str().ok());
    AuthService::new(appState).identifyMember(authorizationHeader, deniedMessage).await
}

async fn identifyFromHeaders(requestParts: &Parts, appState: &AppState) -> Result<User, ApiError> {
    let authorizationHeader = requestParts.headers.get(AUTHORIZATION).and_then(|value| value.to_str().ok());
    AuthService::new(appState).identifyCaller(authorizationHeader).await
}
