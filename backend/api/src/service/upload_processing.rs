//! Runs the CPU-heavy image rules off the async workers and turns their
//! outcome into API errors with the status each endpoint uses.

use axum::http::StatusCode;

use crate::constant::ErrorMessage;
use crate::error::{ApiError, ApiResult};
use crate::service::image_rules::{checkGifAnimation, encodePng, normalizeImage};

/// The upload as a normalised PNG; rule violations answer `rejectionStatus`.
pub async fn convertToNormalizedPng(uploadBytes: Vec<u8>, stillPngOnly: bool, rejectionStatus: StatusCode) -> ApiResult<Vec<u8>> {
    let converted = tokio::task::spawn_blocking(move || convertImage(&uploadBytes, stillPngOnly)).await
        .map_err(|_| ApiError::new(StatusCode::INTERNAL_SERVER_ERROR, ErrorMessage::InternalFailure))?;
    converted.map_err(|errorMessage| describeRejection(errorMessage, rejectionStatus))
}

/// Checks an animated polaroid's size and frame count (400 when too big).
pub async fn checkGifInBackground(gifBytes: Vec<u8>) -> ApiResult<()> {
    let checked = tokio::task::spawn_blocking(move || checkGifAnimation(&gifBytes)).await
        .map_err(|_| ApiError::new(StatusCode::INTERNAL_SERVER_ERROR, ErrorMessage::InternalFailure))?;
    checked.map_err(ApiError::rejectUpload)
}

fn convertImage(uploadBytes: &[u8], stillPngOnly: bool) -> Result<Vec<u8>, ErrorMessage> {
    let normalizedImage = normalizeImage(uploadBytes, stillPngOnly)?;
    encodePng(&normalizedImage).map_err(|_| ErrorMessage::InternalFailure)
}

fn describeRejection(errorMessage: ErrorMessage, rejectionStatus: StatusCode) -> ApiError {
    if errorMessage == ErrorMessage::InternalFailure {
        return ApiError::new(StatusCode::INTERNAL_SERVER_ERROR, errorMessage);
    }
    ApiError::new(rejectionStatus, errorMessage)
}
