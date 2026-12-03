//! Request extractors that identify the caller before a handler runs.

use std::convert::Infallible;
use std::net::SocketAddr;

use axum::extract::{ConnectInfo, FromRequestParts};
use axum::http::header::{AUTHORIZATION, ORIGIN};
use axum::http::request::Parts;

use crate::constant::{AccountText, ErrorMessage, TokenPart};
use crate::error::ApiError;
use crate::model::{Member, User};
use crate::service::AuthService;
use crate::service::token_service::{hashSecret, isMemberToken};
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

/// A signed-in caller and, for members, the SHA-256 of their session
/// token (logout and withdrawal end that session).
pub struct SessionCaller {
    user: User,
    sessionHash: Option<Vec<u8>>,
}

impl SessionCaller {
    pub fn getUser(&self) -> &User {
        &self.user
    }

    pub fn getSessionHash(&self) -> Option<&[u8]> {
        self.sessionHash.as_deref()
    }
}

impl FromRequestParts<AppState> for SessionCaller {
    type Rejection = ApiError;

    async fn from_request_parts(requestParts: &mut Parts, appState: &AppState) -> Result<Self, Self::Rejection> {
        let user = identifyFromHeaders(requestParts, appState).await?;
        let bearerToken = readAuthorization(requestParts).and_then(|header| header.strip_prefix(TokenPart::BearerPrefix.getText()));
        let sessionHash = bearerToken.filter(|token| isMemberToken(token)).map(hashSecret);
        Ok(Self { user, sessionHash })
    }
}

/// The caller when the request carries a valid token, else nobody (social
/// login start remembers a calling visitor but needs no token).
pub struct OptionalCaller {
    user: Option<User>,
}

impl OptionalCaller {
    pub fn getUser(&self) -> Option<&User> {
        self.user.as_ref()
    }
}

impl FromRequestParts<AppState> for OptionalCaller {
    type Rejection = Infallible;

    async fn from_request_parts(requestParts: &mut Parts, appState: &AppState) -> Result<Self, Self::Rejection> {
        let user = identifyFromHeaders(requestParts, appState).await.ok();
        Ok(Self { user })
    }
}

/// The `Origin` header, empty when absent.
pub struct RequestOrigin {
    origin: String,
}

impl RequestOrigin {
    pub fn getOrigin(&self) -> &str {
        &self.origin
    }
}

impl FromRequestParts<AppState> for RequestOrigin {
    type Rejection = Infallible;

    async fn from_request_parts(requestParts: &mut Parts, _appState: &AppState) -> Result<Self, Self::Rejection> {
        let origin = requestParts.headers.get(ORIGIN).and_then(|value| value.to_str().ok()).unwrap_or_default().to_owned();
        Ok(Self { origin })
    }
}

/// The client address for login rate limits: Cloudflare's client address
/// when the request came through Cloudflare, else the peer address.
pub struct ClientAddress {
    address: String,
}

impl ClientAddress {
    pub fn getAddress(&self) -> &str {
        &self.address
    }
}

impl FromRequestParts<AppState> for ClientAddress {
    type Rejection = Infallible;

    async fn from_request_parts(requestParts: &mut Parts, _appState: &AppState) -> Result<Self, Self::Rejection> {
        let readHeader = |headerName: AccountText| requestParts.headers.get(headerName.getText()).and_then(|value| value.to_str().ok());
        let cloudflareAddress = readHeader(AccountText::CloudflareRay).and(readHeader(AccountText::CloudflareClientAddress));
        let peerAddress = requestParts.extensions.get::<ConnectInfo<SocketAddr>>().map(|connectInfo| connectInfo.0.ip().to_string());
        let address = cloudflareAddress.map(str::to_owned).or(peerAddress).unwrap_or_else(|| AccountText::UnknownClient.getText().to_owned());
        Ok(Self { address })
    }
}

fn readAuthorization(requestParts: &Parts) -> Option<&str> {
    requestParts.headers.get(AUTHORIZATION).and_then(|value| value.to_str().ok())
}
