//! `/api/stickers`, `/api/stickers/preview`, `/api/photos`, `/api/jobs`.

use axum::Json;
use axum::extract::multipart::MultipartRejection;
use axum::extract::{Multipart, State};
use axum::http::StatusCode;
use axum::http::header::CACHE_CONTROL;
use serde_json::Value;

use crate::constant::{ErrorMessage, FormField, HeaderText};
use crate::controller::caller::ReadyCaller;
use crate::controller::upload_reader::readUploadForm;
use crate::error::ApiResult;
use crate::service::{PhotoService, StickerJobService};
use crate::state::AppState;

/// `POST /api/stickers` → 202 `{id, state: "queued"}`.
pub async fn createSticker(State(appState): State<AppState>, caller: ReadyCaller, multipart: Result<Multipart, MultipartRejection>) -> ApiResult<(StatusCode, Json<Value>)> {
    let uploadForm = readUploadForm(multipart, FormField::Photo, ErrorMessage::PhotoTooLarge).await?;
    let queuedJob = StickerJobService::new(&appState, caller.getUser()).enqueueSticker(&uploadForm).await?;
    Ok((StatusCode::ACCEPTED, Json(queuedJob)))
}

pub async fn previewSticker(State(appState): State<AppState>, caller: ReadyCaller, multipart: Result<Multipart, MultipartRejection>) -> ApiResult<([(axum::http::HeaderName, &'static str); 1], Json<Value>)> {
    let uploadForm = readUploadForm(multipart, FormField::Photo, ErrorMessage::PhotoTooLarge).await?;
    let preview = StickerJobService::new(&appState, caller.getUser()).previewSticker(&uploadForm).await?;
    Ok(([(CACHE_CONTROL, HeaderText::PrivateNoStore.getText())], Json(preview)))
}

/// `POST /api/photos` → 201 with the new asset.
pub async fn addPhoto(State(appState): State<AppState>, caller: ReadyCaller, multipart: Result<Multipart, MultipartRejection>) -> ApiResult<(StatusCode, Json<Value>)> {
    let uploadForm = readUploadForm(multipart, FormField::Photo, ErrorMessage::PhotoTooLarge).await?;
    let photoAsset = PhotoService::new(&appState, caller.getUser()).addPhoto(&uploadForm).await?;
    Ok((StatusCode::CREATED, Json(photoAsset)))
}

pub async fn listJobs(State(appState): State<AppState>, caller: ReadyCaller) -> ApiResult<Json<Value>> {
    let mlJobs = StickerJobService::new(&appState, caller.getUser()).listJobs().await?;
    Ok(Json(mlJobs))
}
