//! `/api/goods/*`: barcode lookups, photo searches, and the goods linked
//! to a sticker.

use axum::Json;
use axum::body::Bytes;
use axum::extract::multipart::MultipartRejection;
use axum::extract::{Multipart, Path, State};
use axum::http::StatusCode;
use serde_json::Value;

use crate::constant::{ErrorMessage, FormField};
use crate::controller::caller::ReadyCaller;
use crate::controller::request_body::parseJsonBody;
use crate::controller::upload_reader::readUploadForm;
use crate::error::ApiResult;
use crate::model::GoodsChoice;
use crate::service::{GoodsSearchService, GoodsService};
use crate::state::AppState;

/// `GET /api/goods/barcodes/{code}`
pub async fn lookupBarcode(State(appState): State<AppState>, caller: ReadyCaller, Path(code): Path<String>) -> ApiResult<Json<Value>> {
    Ok(Json(GoodsService::new(&appState, caller.getUser()).lookupBarcode(&code).await?))
}

/// `POST /api/goods/searches` → 202 `{id, state: "running"}`.
pub async fn startSearch(State(appState): State<AppState>, caller: ReadyCaller, multipart: Result<Multipart, MultipartRejection>) -> ApiResult<(StatusCode, Json<Value>)> {
    let uploadForm = readUploadForm(multipart, FormField::Photo, ErrorMessage::PhotoTooLarge).await?;
    let started = GoodsSearchService::new(&appState, caller.getUser()).startSearch(&uploadForm).await?;
    Ok((StatusCode::ACCEPTED, Json(started)))
}

/// `GET /api/goods/searches/{id}`
pub async fn readSearch(State(appState): State<AppState>, caller: ReadyCaller, Path(searchId): Path<String>) -> ApiResult<Json<Value>> {
    Ok(Json(GoodsSearchService::new(&appState, caller.getUser()).readSearch(&searchId).await?))
}

/// `PUT /api/goods/assets/{id}/product` → `{metadata}`.
pub async fn changeStickerGoods(State(appState): State<AppState>, caller: ReadyCaller, Path(stickerId): Path<String>, rawBody: Bytes) -> ApiResult<Json<Value>> {
    let goodsChoice: GoodsChoice = parseJsonBody(&rawBody, ErrorMessage::InputInvalid)?;
    Ok(Json(GoodsService::new(&appState, caller.getUser()).changeStickerGoods(&stickerId, &goodsChoice).await?))
}
