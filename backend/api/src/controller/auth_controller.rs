//! `/auth/*`: visitors, social login and signup, the member's profile,
//! avatar, logout and withdrawal.

use axum::Json;
use axum::body::Body;
use axum::extract::{Path, State};
use axum::http::header::{CONTENT_TYPE, ORIGIN};
use axum::http::{HeaderMap, StatusCode};
use axum::response::{IntoResponse, Response};
use serde_json::Value;

use crate::constant::{AccountLimit, ContentType, ErrorMessage, ResponseField};
use crate::controller::caller::{ClientAddress, OptionalCaller, RequestOrigin, SessionCaller, SignedInCaller};
use crate::controller::request_body::readLimitedJson;
use crate::error::{ApiError, ApiResult};
use crate::model::{DeletionForm, LoginFinishForm, LoginStartForm, ProfileForm, RegistrationForm, SignupCancelForm};
use crate::service::{AccountService, AuthService, SocialLoginService};
use crate::state::AppState;

/// `POST /auth/guest`: only the app's own origin may start a visitor.
pub async fn createVisitor(State(appState): State<AppState>, requestHeaders: HeaderMap) -> ApiResult<Json<Value>> {
    let origin = requestHeaders.get(ORIGIN).and_then(|value| value.to_str().ok()).unwrap_or_default();
    if !appState.getAppConfig().isAllowedOrigin(origin) {
        return Err(ApiError::new(StatusCode::FORBIDDEN, ErrorMessage::AppOriginRequired));
    }
    let visitorToken = AuthService::new(&appState).createVisitor().await?;
    Ok(Json(serde_json::json!({ ResponseField::Token.getText(): visitorToken })))
}

/// `GET /auth/me`
pub async fn describeCurrentCaller(State(appState): State<AppState>, caller: SignedInCaller) -> ApiResult<Json<Value>> {
    Ok(Json(AccountService::new(&appState).describeCaller(caller.getUser()).await?))
}

/// `GET /auth/providers` (public).
pub async fn listProviders(State(appState): State<AppState>) -> ApiResult<Json<Value>> {
    Ok(Json(SocialLoginService::new(&appState).listProviders().await?))
}

/// `GET /auth/legal` (public).
pub async fn readLegalNotice(State(appState): State<AppState>) -> ApiResult<Json<Value>> {
    Ok(Json(AccountService::new(&appState).readLegalNotice().await?))
}

/// `POST /auth/{provider}/start`
pub async fn startLogin(State(appState): State<AppState>, Path(provider): Path<String>, caller: OptionalCaller, origin: RequestOrigin, clientAddress: ClientAddress, requestBody: Body) -> ApiResult<Json<Value>> {
    let _startForm: LoginStartForm = readLimitedJson(requestBody, AccountLimit::SmallBodyBytes.getCount(), ErrorMessage::ProfileBodyTooLarge).await?;
    let visitorId = caller.getUser().filter(|user| !user.isMember()).map(|user| user.getUserId());
    let started = SocialLoginService::new(&appState).startLogin(&provider, origin.getOrigin(), clientAddress.getAddress(), visitorId).await?;
    Ok(Json(started))
}

/// `POST /auth/{provider}/complete`
pub async fn completeLogin(State(appState): State<AppState>, Path(provider): Path<String>, origin: RequestOrigin, requestBody: Body) -> ApiResult<Json<Value>> {
    let finishForm: LoginFinishForm = readLimitedJson(requestBody, AccountLimit::LoginBodyBytes.getCount(), ErrorMessage::ProfileBodyTooLarge).await?;
    Ok(Json(SocialLoginService::new(&appState).completeLogin(&provider, &finishForm, origin.getOrigin()).await?))
}

/// `POST /auth/register` (up to 2.9 MB for the photo).
pub async fn registerMember(State(appState): State<AppState>, origin: RequestOrigin, requestBody: Body) -> ApiResult<Json<Value>> {
    let registrationForm: RegistrationForm = readLimitedJson(requestBody, AccountLimit::ProfileBodyBytes.getCount(), ErrorMessage::ProfileBodyTooLarge).await?;
    Ok(Json(SocialLoginService::new(&appState).registerMember(&registrationForm, origin.getOrigin()).await?))
}

/// `POST /auth/register/cancel`
pub async fn cancelSignup(State(appState): State<AppState>, origin: RequestOrigin, requestBody: Body) -> ApiResult<Json<Value>> {
    let cancelForm: SignupCancelForm = readLimitedJson(requestBody, AccountLimit::SmallBodyBytes.getCount(), ErrorMessage::ProfileBodyTooLarge).await?;
    Ok(Json(SocialLoginService::new(&appState).cancelSignup(&cancelForm, origin.getOrigin())?))
}

/// `POST /auth/profile`
pub async fn saveProfile(State(appState): State<AppState>, caller: SignedInCaller, requestBody: Body) -> ApiResult<Json<Value>> {
    if !caller.getUser().isMember() {
        return Err(ApiError::forbid(ErrorMessage::SocialMembersOnly));
    }
    let profileForm: ProfileForm = readLimitedJson(requestBody, AccountLimit::ProfileBodyBytes.getCount(), ErrorMessage::ProfileBodyTooLarge).await?;
    Ok(Json(AccountService::new(&appState).saveProfile(caller.getUser(), &profileForm).await?))
}

/// `GET /auth/avatar`: the member's JPEG or 404.
pub async fn serveAvatar(State(appState): State<AppState>, caller: SignedInCaller) -> ApiResult<Response> {
    let avatar = AccountService::new(&appState).readAvatar(caller.getUser()).await?;
    Ok(([(CONTENT_TYPE, ContentType::Jpeg.getText())], avatar).into_response())
}

/// `POST /auth/logout`
pub async fn logout(State(appState): State<AppState>, caller: SessionCaller) -> ApiResult<Json<Value>> {
    Ok(Json(AccountService::new(&appState).logout(caller.getUser(), caller.getSessionHash()).await?))
}

/// `POST /auth/delete`: 200 when erased, 202 when erasure continues later.
pub async fn deleteAccount(State(appState): State<AppState>, caller: SessionCaller, requestBody: Body) -> ApiResult<(StatusCode, Json<Value>)> {
    if !caller.getUser().isMember() {
        return Err(ApiError::forbid(ErrorMessage::SocialMembersOnly));
    }
    let deletionForm: DeletionForm = readLimitedJson(requestBody, AccountLimit::SmallBodyBytes.getCount(), ErrorMessage::ProfileBodyTooLarge).await?;
    let sessionHash = caller.getSessionHash().unwrap_or_default();
    let (statusCode, deletion) = AccountService::new(&appState).deleteAccount(caller.getUser(), sessionHash, &deletionForm).await?;
    Ok((statusCode, Json(deletion)))
}
