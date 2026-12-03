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
}

pub type ApiResult<Value> = Result<Value, ApiError>;

impl ApiError {
    pub const fn new(statusCode: StatusCode, errorMessage: ErrorMessage) -> Self {
        Self { statusCode, errorMessage }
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

impl From<sqlx::Error> for ApiError {
    fn from(databaseError: sqlx::Error) -> Self {
        eprintln!("database error: {databaseError}");
        Self::new(StatusCode::INTERNAL_SERVER_ERROR, ErrorMessage::InternalFailure)
    }
}

impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        let body = Json(json!({ ResponseField::Detail.getText(): self.errorMessage.getText() }));
        (self.statusCode, body).into_response()
    }
}
