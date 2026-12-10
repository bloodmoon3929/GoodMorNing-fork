//! `/api/assets`, `/api/trash` and `/files/{id}/{file}`.

use axum::Json;
use axum::body::Bytes;
use axum::extract::{Path, Query, State};
use axum::response::Response;
use serde::Deserialize;
use serde_json::Value;

use crate::constant::{ErrorMessage, TRUE_WORDS};
use crate::controller::caller::ReadyCaller;
use crate::controller::file_response::respondWithFile;
use crate::error::{ApiError, ApiResult};
use crate::service::AssetService;
use crate::state::AppState;

#[derive(Deserialize)]
pub struct AssetListQuery {
    #[serde(default, rename = "include_deleted")]
    includeDeleted: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RenameRequest {
    name: String,
}

#[derive(Deserialize, Default)]
pub struct TrashConfirmation {
    #[serde(default)]
    name: String,
}

pub async fn listAssets(State(appState): State<AppState>, caller: ReadyCaller, Query(query): Query<AssetListQuery>) -> ApiResult<Json<Value>> {
    let includeTrashed = TRUE_WORDS.contains(&query.includeDeleted.to_ascii_lowercase().as_str());
    let assets = AssetService::new(&appState, caller.getUser()).listAssets(includeTrashed).await?;
    Ok(Json(assets))
}

pub async fn renameAsset(State(appState): State<AppState>, caller: ReadyCaller, Path(assetId): Path<String>, rawBody: Bytes) -> ApiResult<Json<Value>> {
    let request: RenameRequest = serde_json::from_slice(&rawBody).map_err(|_| ApiError::rejectInput(ErrorMessage::AssetNameInvalid))?;
    Ok(Json(AssetService::new(&appState, caller.getUser()).renameAsset(&assetId, &request.name).await?))
}

/// Reads the raw body so a missing or odd body is a name mismatch (422).
pub async fn trashAsset(State(appState): State<AppState>, caller: ReadyCaller, Path(assetId): Path<String>, rawBody: Bytes) -> ApiResult<Json<Value>> {
    let confirmation: TrashConfirmation = serde_json::from_slice(&rawBody).unwrap_or_default();
    let trashed = AssetService::new(&appState, caller.getUser()).trashAsset(&assetId, &confirmation.name).await?;
    Ok(Json(trashed))
}

pub async fn listTrash(State(appState): State<AppState>, caller: ReadyCaller) -> ApiResult<Json<Value>> {
    let trashedAssets = AssetService::new(&appState, caller.getUser()).listTrash().await?;
    Ok(Json(trashedAssets))
}

pub async fn restoreAsset(State(appState): State<AppState>, caller: ReadyCaller, Path(assetId): Path<String>) -> ApiResult<Json<Value>> {
    let restored = AssetService::new(&appState, caller.getUser()).restoreAsset(&assetId).await?;
    Ok(Json(restored))
}

pub async fn purgeAsset(State(appState): State<AppState>, caller: ReadyCaller, Path(assetId): Path<String>, rawBody: Bytes) -> ApiResult<Json<Value>> {
    let confirmation: TrashConfirmation = serde_json::from_slice(&rawBody).unwrap_or_default();
    Ok(Json(AssetService::new(&appState, caller.getUser()).purgeAsset(&assetId, &confirmation.name).await?))
}

pub async fn serveAssetFile(State(appState): State<AppState>, caller: ReadyCaller, Path((assetId, fileName)): Path<(String, String)>) -> ApiResult<Response> {
    let storedFile = AssetService::new(&appState, caller.getUser()).readAssetFile(&assetId, &fileName).await?;
    Ok(respondWithFile(storedFile))
}
