//! JSON request bodies that answer malformed input with the app's
//! `{"detail": ...}` instead of axum's plain-text rejections.

use axum::body::Bytes;
use axum::extract::{FromRequest, Request};
use serde::de::DeserializeOwned;

use crate::constant::{ErrorMessage, RadarLimit};
use crate::error::{ApiError, ApiResult};
use crate::state::AppState;

/// Parses a JSON body; anything malformed is 422 with `invalidMessage`.
pub fn parseJsonBody<Body: DeserializeOwned>(rawBody: &[u8], invalidMessage: ErrorMessage) -> ApiResult<Body> {
    serde_json::from_slice(rawBody).map_err(|_| ApiError::rejectInput(invalidMessage))
}

/// A JSON body of at most `byteLimit` bytes (413 with `tooLargeMessage`),
/// malformed bodies 422 `입력한 내용을 확인해 주세요.`.
pub async fn readLimitedJson<Body: DeserializeOwned>(requestBody: axum::body::Body, byteLimit: usize, tooLargeMessage: ErrorMessage) -> ApiResult<Body> {
    let bodyBytes = axum::body::to_bytes(requestBody, byteLimit).await
        .map_err(|_| ApiError::reportTooLarge(tooLargeMessage))?;
    parseJsonBody(&bodyBytes, ErrorMessage::InputInvalid)
}

/// A radar request body: at most 1 KiB (else 413), and parsed without ever
/// echoing the sent values (a location) back (422).
pub struct RadarBody {
    bodyBytes: Bytes,
}

impl RadarBody {
    pub fn parseRequest<Body: DeserializeOwned>(&self) -> ApiResult<Body> {
        parseJsonBody(&self.bodyBytes, ErrorMessage::RadarLocationInvalid)
    }
}

impl FromRequest<AppState> for RadarBody {
    type Rejection = ApiError;

    async fn from_request(request: Request, _appState: &AppState) -> Result<Self, Self::Rejection> {
        let bodyLimit = RadarLimit::BodyBytes.getCount();
        let bodyBytes = axum::body::to_bytes(request.into_body(), bodyLimit).await
            .map_err(|_| ApiError::reportTooLarge(ErrorMessage::RadarBodyTooLarge))?;
        Ok(Self { bodyBytes })
    }
}
