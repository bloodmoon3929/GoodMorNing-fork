//! `/api/notebook/files`: attachments for notebook pages.

use axum::Json;
use axum::extract::multipart::MultipartRejection;
use axum::extract::{Multipart, Path, State};
use axum::http::StatusCode;
use axum::response::Response;
use serde_json::Value;

use crate::constant::{ErrorMessage, FormField};
use crate::controller::caller::ReadyCaller;
use crate::controller::file_response::respondWithFile;
use crate::controller::upload_reader::readUploadForm;
use crate::error::ApiResult;
use crate::service::AttachmentService;
use crate::state::AppState;

/// `POST /api/notebook/files` → 201 `{__gmFile, name, type}`.
pub async fn uploadAttachment(State(appState): State<AppState>, caller: ReadyCaller, multipart: Result<Multipart, MultipartRejection>) -> ApiResult<(StatusCode, Json<Value>)> {
    let uploadForm = readUploadForm(multipart, FormField::Attachment, ErrorMessage::AttachmentTooLarge).await?;
    let attachment = AttachmentService::new(&appState, caller.getUser()).uploadAttachment(&uploadForm).await?;
    Ok((StatusCode::CREATED, Json(attachment)))
}

pub async fn downloadAttachment(State(appState): State<AppState>, caller: ReadyCaller, Path(fileId): Path<String>) -> ApiResult<Response> {
    let storedFile = AttachmentService::new(&appState, caller.getUser()).readAttachment(&fileId).await?;
    Ok(respondWithFile(storedFile))
}
