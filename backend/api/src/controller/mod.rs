//! Controller layer (View): HTTP routes. Handlers stay thin and call services.

mod asset_controller;
mod attachment_controller;
mod auth_controller;
pub mod caller;
mod file_response;
mod health_controller;
mod notebook_controller;
mod sticker_controller;
mod upload_reader;

use std::time::Duration;

use axum::Router;
use axum::extract::DefaultBodyLimit;
use axum::http::header::{AUTHORIZATION, CONTENT_TYPE};
use axum::http::{HeaderValue, Method};
use axum::routing::{get, post};
use tower_http::cors::CorsLayer;

use crate::state::AppState;

const CORS_CACHE_SECONDS: u64 = 600;

pub fn buildRouter(appState: AppState) -> Router {
    let corsLayer = buildCorsLayer(&appState);
    Router::new()
        .route("/api/health", get(health_controller::reportHealth))
        .route("/auth/guest", post(auth_controller::createVisitor))
        .route("/auth/me", get(auth_controller::describeCurrentCaller))
        .route("/api/notebook/books", get(notebook_controller::listBooks).post(notebook_controller::createBook))
        .route("/api/notebook/pages", get(notebook_controller::listPageKeys).post(notebook_controller::appendPage))
        .route("/api/notebook/pages/{pageKey}", get(notebook_controller::readPage).put(notebook_controller::savePage))
        .merge(buildStudioRoutes())
        .layer(corsLayer)
        .with_state(appState)
}

/// Treasure box, files and AI routes. Uploads stream through
/// `upload_reader`, which enforces the 16 MiB limit with JSON errors, so
/// axum's default body limit is lifted on those routes only.
fn buildStudioRoutes() -> Router<AppState> {
    Router::new()
        .route("/api/assets", get(asset_controller::listAssets))
        .route("/api/assets/{assetId}/trash", post(asset_controller::trashAsset))
        .route("/api/trash", get(asset_controller::listTrash))
        .route("/api/trash/{assetId}/restore", post(asset_controller::restoreAsset))
        .route("/files/{assetId}/{fileName}", get(asset_controller::serveAssetFile))
        .route("/api/jobs", get(sticker_controller::listJobs))
        .route("/api/notebook/files/{fileId}", get(attachment_controller::downloadAttachment))
        .merge(buildUploadRoutes())
}

fn buildUploadRoutes() -> Router<AppState> {
    Router::new()
        .route("/api/stickers", post(sticker_controller::createSticker))
        .route("/api/stickers/preview", post(sticker_controller::previewSticker))
        .route("/api/photos", post(sticker_controller::addPhoto))
        .route("/api/notebook/files", post(attachment_controller::uploadAttachment))
        .layer(DefaultBodyLimit::disable())
}

/// Same policy as the Python API: listed origins, bearer tokens, no cookies.
fn buildCorsLayer(appState: &AppState) -> CorsLayer {
    let allowedOrigins: Vec<HeaderValue> = appState.getAppConfig().getAllowedOrigins().iter()
        .filter_map(|origin| HeaderValue::from_str(origin).ok())
        .collect();
    CorsLayer::new()
        .allow_origin(allowedOrigins)
        .allow_methods([Method::GET, Method::POST, Method::PUT, Method::OPTIONS])
        .allow_headers([AUTHORIZATION, CONTENT_TYPE])
        .max_age(Duration::from_secs(CORS_CACHE_SECONDS))
}
