//! Controller layer (View): HTTP routes. Handlers stay thin and call services.

mod auth_controller;
pub mod caller;
mod health_controller;
mod notebook_controller;

use std::time::Duration;

use axum::Router;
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
        .layer(corsLayer)
        .with_state(appState)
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
