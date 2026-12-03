//! One error type for every layer. It becomes `{"detail": "..."}` with the
//! matching status, the shape the Flutter app reads.

use axum::Json;
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use serde_json::json;

use crate::constant::{ErrorMessage, ResponseField};

#[derive(Debug)]
pub struct ApiError {
    statusCode: StatusCode,
    errorMessage: ErrorMessage,
    /// A message the AI worker wrote, passed to the app unchanged.
    forwardedDetail: Option<String>,
}

pub type ApiResult<Value> = Result<Value, ApiError>;

impl ApiError {
    pub const fn new(statusCode: StatusCode, errorMessage: ErrorMessage) -> Self {
        Self { statusCode, errorMessage, forwardedDetail: None }
    }

    pub const fn rejectInput(errorMessage: ErrorMessage) -> Self {
        Self::new(StatusCode::UNPROCESSABLE_ENTITY, errorMessage)
    }

    pub const fn reportMissing(errorMessage: ErrorMessage) -> Self {
        Self::new(StatusCode::NOT_FOUND, errorMessage)
    }

    pub const fn reportConflict(errorMessage: ErrorMessage) -> Self {
        Self::new(StatusCode::CONFLICT, errorMessage)
    }

    pub const fn reportTooLarge(errorMessage: ErrorMessage) -> Self {
        Self::new(StatusCode::PAYLOAD_TOO_LARGE, errorMessage)
    }

    pub const fn rejectUpload(errorMessage: ErrorMessage) -> Self {
        Self::new(StatusCode::BAD_REQUEST, errorMessage)
    }

    /// An error whose text came from the AI worker (already user-facing Korean).
    pub fn forwardDetail(statusCode: StatusCode, forwardedDetail: String) -> Self {
        Self { statusCode, errorMessage: ErrorMessage::InternalFailure, forwardedDetail: Some(forwardedDetail) }
    }

    pub const fn forbid(errorMessage: ErrorMessage) -> Self {
        Self::new(StatusCode::FORBIDDEN, errorMessage)
    }

    pub const fn throttle(errorMessage: ErrorMessage) -> Self {
        Self::new(StatusCode::TOO_MANY_REQUESTS, errorMessage)
    }

    pub const fn reportBusy(errorMessage: ErrorMessage) -> Self {
        Self::new(StatusCode::SERVICE_UNAVAILABLE, errorMessage)
    }

    pub const fn reportFailure() -> Self {
        Self::new(StatusCode::INTERNAL_SERVER_ERROR, ErrorMessage::InternalFailure)
    }

    pub const fn requireProfile() -> Self {
        Self::new(StatusCode::PRECONDITION_REQUIRED, ErrorMessage::ProfileRequired)
    }

    pub const fn requireLogin() -> Self {
        Self::new(StatusCode::UNAUTHORIZED, ErrorMessage::LoginRequired)
    }

    pub fn getStatusCode(&self) -> StatusCode {
        self.statusCode
    }

    pub fn getErrorMessage(&self) -> ErrorMessage {
        self.errorMessage
    }
}

impl From<std::io::Error> for ApiError {
    fn from(storageError: std::io::Error) -> Self {
        eprintln!("storage error: {storageError}");
        Self::new(StatusCode::INTERNAL_SERVER_ERROR, ErrorMessage::InternalFailure)
    }
}

impl From<sqlx::Error> for ApiError {
    fn from(databaseError: sqlx::Error) -> Self {
        eprintln!("database error: {databaseError}");
        Self::new(StatusCode::INTERNAL_SERVER_ERROR, ErrorMessage::InternalFailure)
    }
}

impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        let detailText = self.forwardedDetail.unwrap_or_else(|| self.errorMessage.getText().to_owned());
        let body = Json(json!({ ResponseField::Detail.getText(): detailText }));
        (self.statusCode, body).into_response()
    }
}
