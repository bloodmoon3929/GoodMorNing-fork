//! `/api/health`: the API's own status merged with the AI worker's report
//! (GPU, model readiness). Still healthy when the worker is down.

use serde_json::{Map, Value, json};

use crate::constant::{HealthValue, ResponseField};
use crate::repository::MlWorkerClient;
use crate::state::AppState;

/// Worker fields that never replace the API's own.
const PROTECTED_FIELDS: [ResponseField; 2] = [ResponseField::Status, ResponseField::Engine];

pub async fn reportHealth(appState: &AppState) -> Value {
    let workerUrl = appState.getAppConfig().getMlWorkerUrl();
    let workerHealth = MlWorkerClient::new(appState.getWorkerClient(), workerUrl).fetchHealth().await;
    let mut healthReport = describeApiHealth(workerHealth.is_some());
    for (fieldName, fieldValue) in workerHealth.unwrap_or_default() {
        if !PROTECTED_FIELDS.iter().any(|protectedField| protectedField.getText() == fieldName) {
            healthReport.insert(fieldName, fieldValue);
        }
    }
    Value::Object(healthReport)
}

fn describeApiHealth(workerReady: bool) -> Map<String, Value> {
    let healthReport = json!({
        ResponseField::Status.getText(): HealthValue::Healthy.getText(),
        ResponseField::Engine.getText(): HealthValue::EngineName.getText(),
        ResponseField::WorkerReady.getText(): workerReady,
        ResponseField::Gpu.getText(): Value::Null,
        ResponseField::PhotoReady.getText(): false,
        ResponseField::DepthReady.getText(): false,
    });
    healthReport.as_object().cloned().unwrap_or_default()
}
