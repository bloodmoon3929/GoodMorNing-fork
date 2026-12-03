//! Request extractors that identify the caller before a handler runs.

use axum::extract::FromRequestParts;
use axum::http::StatusCode;
use axum::http::header::AUTHORIZATION;
use axum::http::request::Parts;

use crate::constant::ErrorMessage;
use crate::error::ApiError;
use crate::model::User;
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
            return Err(ApiError::new(StatusCode::PRECONDITION_REQUIRED, ErrorMessage::ProfileRequired));
        }
        Ok(Self { user })
    }
}

async fn identifyFromHeaders(requestParts: &Parts, appState: &AppState) -> Result<User, ApiError> {
    let authorizationHeader = requestParts.headers.get(AUTHORIZATION).and_then(|value| value.to_str().ok());
    AuthService::new(appState).identifyCaller(authorizationHeader).await
}
