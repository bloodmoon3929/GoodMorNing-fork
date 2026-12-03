use axum::Json;
use axum::extract::State;
use axum::http::header::ORIGIN;
use axum::http::{HeaderMap, StatusCode};
use serde_json::{Value, json};

use crate::constant::{ErrorMessage, ResponseField};
use crate::controller::caller::SignedInCaller;
use crate::error::{ApiError, ApiResult};
use crate::service::{AuthService, describeCaller};
use crate::state::AppState;

/// `POST /auth/guest`: only the app's own origin may start a visitor.
pub async fn createVisitor(State(appState): State<AppState>, requestHeaders: HeaderMap) -> ApiResult<Json<Value>> {
    let origin = requestHeaders.get(ORIGIN).and_then(|value| value.to_str().ok()).unwrap_or_default();
    if !appState.getAppConfig().isAllowedOrigin(origin) {
        return Err(ApiError::new(StatusCode::FORBIDDEN, ErrorMessage::AppOriginRequired));
    }
    let visitorToken = AuthService::new(&appState).createVisitor().await?;
    Ok(Json(json!({ ResponseField::Token.getText(): visitorToken })))
}

/// `GET /auth/me`
pub async fn describeCurrentCaller(caller: SignedInCaller) -> Json<Value> {
    Json(describeCaller(caller.getUser()))
}
