use axum::Json;
use serde_json::{Value, json};

use crate::constant::{HealthValue, ResponseField};

/// `GET /api/health` (AI worker status joins this in a later stage).
pub async fn reportHealth() -> Json<Value> {
    Json(json!({
        ResponseField::Status.getText(): HealthValue::Healthy.getText(),
        ResponseField::Engine.getText(): HealthValue::EngineName.getText(),
    }))
}
