//! Controller layer (View): HTTP routes. Handlers stay thin and call services.

mod asset_controller;
mod attachment_controller;
mod auth_controller;
pub mod caller;
mod catalog_controller;
mod collector_controller;
mod file_response;
mod friend_controller;
mod goods_controller;
mod health_controller;
mod nearby_controller;
mod notebook_controller;
mod request_body;
pub mod request_guard;
mod sticker_controller;
mod study_controller;
mod upload_reader;

use std::time::Duration;

use axum::Router;
use axum::extract::DefaultBodyLimit;
use axum::middleware::from_fn_with_state;
use axum::http::header::{AUTHORIZATION, CONTENT_TYPE};
use axum::http::{HeaderValue, Method};
use axum::routing::{any, get, post, put};
use tower_http::cors::CorsLayer;

use crate::state::AppState;

const CORS_CACHE_SECONDS: u64 = 600;

pub fn buildRouter(appState: AppState) -> Router {
    let corsLayer = buildCorsLayer(&appState);
    Router::new()
        .route("/api/health", get(health_controller::reportHealth))
        .route("/api/notebook/books", get(notebook_controller::listBooks).post(notebook_controller::createBook))
        .route("/api/notebook/pages", get(notebook_controller::listPageKeys).post(notebook_controller::appendPage))
        .route("/api/notebook/pages/{pageKey}", get(notebook_controller::readPage).put(notebook_controller::savePage))
        .merge(buildAccountRoutes())
        .merge(buildStudioRoutes())
        .merge(buildGoodsRoutes())
        .merge(buildCollectorRoutes())
        .merge(buildNearbyRoutes())
        .layer(from_fn_with_state(appState.clone(), request_guard::guardRequest))
        .layer(corsLayer)
        .with_state(appState)
}

fn buildStudyRoutes() -> Router<AppState> {
    Router::new()
        .route("/api/study/sessions", put(study_controller::saveStudy))
        .layer(DefaultBodyLimit::max(6 * 1024 * 1024))
}

/// Accounts: `/auth/me`, social login and signup, profile, withdrawal.
fn buildAccountRoutes() -> Router<AppState> {
    Router::new()
        .route("/auth/guest", post(auth_controller::createVisitor))
        .route("/auth/me", get(auth_controller::describeCurrentCaller))
        .route("/auth/providers", get(auth_controller::listProviders))
        .route("/auth/legal", get(auth_controller::readLegalNotice))
        .route("/auth/{provider}/start", post(auth_controller::startLogin))
        .route("/auth/{provider}/complete", post(auth_controller::completeLogin))
        .route("/auth/register", post(auth_controller::registerMember))
        .route("/auth/register/cancel", post(auth_controller::cancelSignup))
        .route("/auth/profile", post(auth_controller::saveProfile))
        .route("/auth/avatar", get(auth_controller::serveAvatar))
        .route("/auth/logout", post(auth_controller::logout))
        .route("/auth/delete", post(auth_controller::deleteAccount))
        .layer(DefaultBodyLimit::disable())
}

/// Barcodes, photo searches and the goods linked to a sticker.
fn buildGoodsRoutes() -> Router<AppState> {
    Router::new()
        .route("/api/goods/barcodes/{code}", get(goods_controller::lookupBarcode))
        .route("/api/goods/searches/{searchId}", get(goods_controller::readSearch))
        .route("/api/goods/assets/{stickerId}/product", put(goods_controller::changeStickerGoods))
        .merge(buildCatalogRoutes())
}

/// The catalog management page, the presentation list, and the Python
/// admin console paths answered with 410.
fn buildCatalogRoutes() -> Router<AppState> {
    Router::new()
        .route("/api/presentation/catalog", get(catalog_controller::presentCatalog))
        .route("/api/admin/catalog/access", post(catalog_controller::describeAccess))
        .route("/api/admin/catalog/list", post(catalog_controller::listProducts))
        .route("/api/admin/catalog/save", post(catalog_controller::saveProduct))
        .route("/api/admin/catalog/retire", post(catalog_controller::retireProduct))
        .route("/api/admin/catalog/enroll", any(catalog_controller::refuseRemovedAdmin))
        .route("/api/admin/catalog-enrollment/{*rest}", any(catalog_controller::refuseRemovedAdmin))
        .route("/api/admin/remote/{*rest}", any(catalog_controller::refuseRemovedAdmin))
        .route("/api/admin/approvals/{*rest}", any(catalog_controller::refuseRemovedAdmin))
        .route("/api/admin/summary", any(catalog_controller::refuseRemovedAdmin))
        .route("/api/admin/query", any(catalog_controller::refuseRemovedAdmin))
}

/// Treasure box, files and AI routes. Uploads stream through
/// `upload_reader`, which enforces the 16 MiB limit with JSON errors, so
/// axum's default body limit is lifted on those routes only.
fn buildStudioRoutes() -> Router<AppState> {
    Router::new()
        .route("/api/assets", get(asset_controller::listAssets))
        .route("/api/assets/{assetId}/trash", post(asset_controller::trashAsset))
        .route("/api/assets/{assetId}/rename", post(asset_controller::renameAsset))
        .route("/api/trash", get(asset_controller::listTrash))
        .route("/api/trash/{assetId}/restore", post(asset_controller::restoreAsset))
        .route("/api/trash/{assetId}/purge", post(asset_controller::purgeAsset))
        .route("/files/{assetId}/{fileName}", get(asset_controller::serveAssetFile))
        .route("/api/jobs", get(sticker_controller::listJobs))
        .route("/api/diaries", get(notebook_controller::listPrototypeDiaries))
        .route("/api/notebook/files/{fileId}", get(attachment_controller::downloadAttachment))
        .merge(buildUploadRoutes())
        .merge(buildStudyRoutes())
}

fn buildUploadRoutes() -> Router<AppState> {
    Router::new()
        .route("/api/stickers", post(sticker_controller::createSticker))
        .route("/api/stickers/preview", post(sticker_controller::previewSticker))
        .route("/api/photos", post(sticker_controller::addPhoto))
        .route("/api/notebook/files", post(attachment_controller::uploadAttachment))
        .route("/api/goods/searches", post(goods_controller::startSearch))
        .layer(DefaultBodyLimit::disable())
}

/// What a collector publishes: 훔쳐보기 diaries, the one-page publication,
/// and which diaries friends and the radar may see.
fn buildSharingRoutes() -> Router<AppState> {
    Router::new()
        .route("/api/collectors/browse", get(collector_controller::listBrowse).post(collector_controller::publishBrowse))
        .route("/api/collectors/browse/{diary_id}/withdraw", post(collector_controller::withdrawBrowse))
        .route("/api/collectors/publication", get(collector_controller::readPublication).post(collector_controller::publishPage))
        .route("/api/collectors/sharing", get(collector_controller::listSharing).post(collector_controller::updateSharing))
        .route("/api/collectors/sharing/refresh", post(collector_controller::refreshSharing))
}

/// Collectors (교류): public diaries, guestbook, visits,
/// friends and messages. Friend routes share one path parameter name: a
/// public id for `request`, a thread id for `respond`.
fn buildCollectorRoutes() -> Router<AppState> {
    Router::new()
        .route("/api/collectors/diaries/{publicId}", get(collector_controller::openDiary))
        .route("/api/collectors/diaries/{publicId}/image/{slot}", get(collector_controller::serveDiaryImage))
        .route("/api/collectors/diaries/{publicId}/guestbook", get(collector_controller::readDiaryGuestbook).post(collector_controller::writeDiaryGuestbook))
        .route("/api/collectors/profiles/{publicId}", get(collector_controller::readCollectorProfile))
        .route("/api/collectors/guestbook", get(collector_controller::readOwnGuestbook))
        .route("/api/collectors/visits", get(collector_controller::listVisits))
        .route("/api/collectors/friends", get(friend_controller::listFriends))
        .route("/api/collectors/friends/{identifier}/request", post(friend_controller::requestFriend))
        .route("/api/collectors/friends/{identifier}/respond", post(friend_controller::respondToFriend))
        .route("/api/collectors/messages/{thread}", get(friend_controller::listMessages).post(friend_controller::sendMessage))
        .merge(buildSharingRoutes())
}

/// The radar. Bodies are read by `RadarBody` (1 KiB, JSON errors).
fn buildNearbyRoutes() -> Router<AppState> {
    Router::new()
        .route("/api/nearby/start", post(nearby_controller::startSharing))
        .route("/api/nearby/update", post(nearby_controller::updatePosition))
        .route("/api/nearby/watch", post(nearby_controller::watchRadar))
        .route("/api/nearby/stop", post(nearby_controller::stopSharing))
        .route("/api/nearby/collectors", get(collector_controller::listNearbyCollectors))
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
