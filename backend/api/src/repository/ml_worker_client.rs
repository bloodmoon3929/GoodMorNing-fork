//! The Python AI worker's local HTTP (`ml_worker.py`, 127.0.0.1:8789):
//! `/health` for GPU and model readiness, `/preview` for a quick cutout.

use std::time::Duration;

use reqwest::StatusCode;
use serde_json::{Map, Value};

use crate::constant::{ContentType, Limit, ResponseField, WorkerAddress};

/// What the worker answered to a preview request.
#[derive(Debug)]
pub enum PreviewOutcome {
    Finished(Vec<u8>),
    Busy,
    Rejected(String),
    Unavailable,
}

pub struct MlWorkerClient<'state> {
    workerClient: &'state reqwest::Client,
    workerUrl: &'state str,
}

impl<'state> MlWorkerClient<'state> {
    pub fn new(workerClient: &'state reqwest::Client, workerUrl: &'state str) -> Self {
        Self { workerClient, workerUrl }
    }

    /// The worker's health report, or `None` when it is not running.
    pub async fn fetchHealth(&self) -> Option<Map<String, Value>> {
        let healthTimeout = Duration::from_millis(Limit::HealthTimeoutMilliseconds.getValue() as u64);
        let response = self.workerClient.get(format!("{}{}", self.workerUrl, WorkerAddress::HealthPath.getText()))
            .timeout(healthTimeout).send().await.ok()?;
        if !response.status().is_success() {
            return None;
        }
        response.json::<Map<String, Value>>().await.ok()
    }

    /// Sends a normalised PNG and the crop box; one preview runs at a time.
    pub async fn requestPreview(&self, pngBytes: Vec<u8>, cropBox: [f64; 4]) -> PreviewOutcome {
        let previewTimeout = Duration::from_secs(Limit::PreviewTimeoutSeconds.getValue() as u64);
        let sent = self.workerClient.post(format!("{}{}", self.workerUrl, WorkerAddress::PreviewPath.getText()))
            .header(reqwest::header::CONTENT_TYPE, ContentType::Png.getText())
            .header(WorkerAddress::BoxHeader.getText(), Value::from(cropBox.to_vec()).to_string())
            .timeout(previewTimeout).body(pngBytes).send().await;
        match sent {
            Ok(response) => readPreviewResponse(response).await,
            Err(_) => PreviewOutcome::Unavailable,
        }
    }
}

async fn readPreviewResponse(response: reqwest::Response) -> PreviewOutcome {
    match response.status() {
        StatusCode::OK => response.bytes().await.map_or(PreviewOutcome::Unavailable, |pngBytes| PreviewOutcome::Finished(pngBytes.to_vec())),
        StatusCode::TOO_MANY_REQUESTS => PreviewOutcome::Busy,
        StatusCode::UNPROCESSABLE_ENTITY => readRejection(response).await,
        _ => PreviewOutcome::Unavailable,
    }
}

async fn readRejection(response: reqwest::Response) -> PreviewOutcome {
    let rejection = response.json::<Map<String, Value>>().await.ok();
    let detailText = rejection.as_ref()
        .and_then(|body| body.get(ResponseField::Detail.getText()))
        .and_then(Value::as_str);
    detailText.map_or(PreviewOutcome::Unavailable, |text| PreviewOutcome::Rejected(text.to_owned()))
}
