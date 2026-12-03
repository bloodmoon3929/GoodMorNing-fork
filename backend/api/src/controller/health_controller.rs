use axum::Json;
use axum::extract::State;
use serde_json::Value;

use crate::service::health_service;
use crate::state::AppState;

/// `GET /api/health`: always 200; AI worker fields join when it answers.
pub async fn reportHealth(State(appState): State<AppState>) -> Json<Value> {
    Json(health_service::reportHealth(&appState).await)
}
