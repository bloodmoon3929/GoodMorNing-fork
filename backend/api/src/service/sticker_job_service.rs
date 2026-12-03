//! Sticker making: the request is checked and queued in `ml_jobs` for the
//! Python worker; previews go straight to the worker's local HTTP.

use axum::http::StatusCode;
use base64::Engine as _;
use base64::engine::general_purpose::STANDARD as BASE64;
use serde_json::{Map, Value, json};
use uuid::Uuid;

use crate::constant::{
    AssetFile, BackgroundMode, DEFAULT_PREVIEW_BOX, DEFAULT_STICKER_BOX, ErrorMessage, GoodsField, JobState, Limit, MINIMUM_BOX_SIDE,
    ResponseField, StickerEngine, StoredField,
};
use crate::error::{ApiError, ApiResult};
use crate::model::{GoodsChoice, StickerOrder, UploadForm, User};
use crate::repository::{FileStore, JobRepository, MlWorkerClient, PreviewOutcome};
use crate::service::asset_presenter::presentJob;
use crate::service::goods_selection::resolveGoodsChoice;
use crate::service::upload_processing::convertToNormalizedPng;
use crate::state::AppState;

/// Goods fields sent with a sticker and their length limits.
const GOODS_FIELDS: [(GoodsField, Limit); 5] = [
    (GoodsField::SearchId, Limit::GoodsSearchIdCharacters),
    (GoodsField::CandidateId, Limit::GoodsCandidateIdCharacters),
    (GoodsField::ManualUrl, Limit::GoodsUrlCharacters),
    (GoodsField::ManualTitle, Limit::GoodsTitleCharacters),
    (GoodsField::Barcode, Limit::GoodsBarcodeCharacters),
];

pub struct StickerJobService<'state> {
    appState: &'state AppState,
    ownerId: Uuid,
}

impl<'state> StickerJobService<'state> {
    pub fn new(appState: &'state AppState, caller: &User) -> Self {
        Self { appState, ownerId: caller.getUserId() }
    }

    /// Checks the request, resolves the goods, stores `source.png` and
    /// queues the job: `{id, state}`.
    pub async fn enqueueSticker(&self, uploadForm: &UploadForm) -> ApiResult<Value> {
        let mut stickerOrder = readStickerOrder(uploadForm)?;
        if self.jobs().countQueuedJobs().await? >= Limit::QueuedJobs.getValue() {
            return Err(ApiError::new(StatusCode::TOO_MANY_REQUESTS, ErrorMessage::StickerQueueFull));
        }
        let photoBytes = uploadForm.getUploadedFile().ok_or(ApiError::rejectInput(ErrorMessage::PhotoRequired))?;
        let sourcePng = convertToNormalizedPng(photoBytes.to_vec(), true, StatusCode::BAD_REQUEST).await?;
        let resolvedGoods = resolveGoodsChoice(self.appState, self.ownerId, &GoodsChoice::readUploadForm(uploadForm)).await?;
        stickerOrder.confirmGoods(resolvedGoods.map(|goods| goods.getSnapshot().clone()).unwrap_or_default());
        let assetId = self.storeSource(&stickerOrder, &sourcePng).await?;
        Ok(json!({ ResponseField::Identifier.getText(): assetId, ResponseField::State.getText(): JobState::Queued.getText() }))
    }

    /// Writes `source.png` and queues the job; returns the asset id.
    async fn storeSource(&self, stickerOrder: &StickerOrder, sourcePng: &[u8]) -> ApiResult<String> {
        let jobId = Uuid::new_v4();
        let assetId = jobId.simple().to_string();
        let fileStore = FileStore::new(self.appState.getAppConfig().getDataDirectory());
        fileStore.writeAssetFile(&assetId, AssetFile::SourceImage, sourcePng).await?;
        let jobInput = stickerOrder.describeJobInput(&assetId, &FileStore::describeAssetFile(&assetId, AssetFile::SourceImage));
        self.jobs().enqueueStickerJob(self.ownerId, jobId, &jobInput).await?;
        Ok(assetId)
    }

    /// The caller's latest 30 jobs, newest first.
    pub async fn listJobs(&self) -> ApiResult<Value> {
        let mlJobs = self.jobs().listRecentJobs(self.ownerId, Limit::ListedJobs.getValue()).await?;
        Ok(Value::Array(mlJobs.iter().map(presentJob).collect()))
    }

    /// `{preview_png}`: the worker's cutout of the boxed goods.
    pub async fn previewSticker(&self, uploadForm: &UploadForm) -> ApiResult<Value> {
        let cropBox = parseCropBox(uploadForm.getTextField(StoredField::Box.getText()), DEFAULT_PREVIEW_BOX)?;
        let photoBytes = uploadForm.getUploadedFile().ok_or(ApiError::rejectInput(ErrorMessage::PhotoRequired))?;
        let sourcePng = convertToNormalizedPng(photoBytes.to_vec(), true, StatusCode::BAD_REQUEST).await?;
        let appConfig = self.appState.getAppConfig();
        let workerClient = MlWorkerClient::new(self.appState.getWorkerClient(), appConfig.getMlWorkerUrl());
        let previewPng = interpretPreview(workerClient.requestPreview(sourcePng, cropBox).await)?;
        Ok(json!({ ResponseField::PreviewPng.getText(): BASE64.encode(previewPng) }))
    }

    fn jobs(&self) -> JobRepository<'state> {
        JobRepository::new(self.appState.getDatabasePool())
    }
}

fn interpretPreview(previewOutcome: PreviewOutcome) -> ApiResult<Vec<u8>> {
    match previewOutcome {
        PreviewOutcome::Finished(previewPng) => Ok(previewPng),
        PreviewOutcome::Busy => Err(ApiError::new(StatusCode::TOO_MANY_REQUESTS, ErrorMessage::PreviewBusy)),
        PreviewOutcome::Rejected(detailText) => Err(ApiError::forwardDetail(StatusCode::UNPROCESSABLE_ENTITY, detailText)),
        PreviewOutcome::Unavailable => Err(ApiError::new(StatusCode::SERVICE_UNAVAILABLE, ErrorMessage::WorkerUnavailable)),
    }
}

/// Name, engine, background mode, crop box and goods fields, checked in
/// the order the Python API checked them.
fn readStickerOrder(uploadForm: &UploadForm) -> ApiResult<StickerOrder> {
    let stickerName = readStickerName(uploadForm)?;
    let engineName = uploadForm.getTextField(StoredField::Engine.getText()).unwrap_or(StickerEngine::Gaussian.getText());
    let backgroundText = uploadForm.getTextField(StoredField::Background.getText()).unwrap_or(BackgroundMode::Automatic.getText());
    let backgroundMode = BackgroundMode::parseText(backgroundText);
    let backgroundMode = backgroundMode.filter(|_| engineName == StickerEngine::Gaussian.getText())
        .ok_or(ApiError::rejectInput(ErrorMessage::StickerOptionInvalid))?;
    let goodsSelection = readGoodsSelection(uploadForm)?;
    let cropBox = parseCropBox(uploadForm.getTextField(StoredField::Box.getText()), DEFAULT_STICKER_BOX)?;
    Ok(StickerOrder::new(stickerName, backgroundMode, cropBox, goodsSelection))
}

fn readStickerName(uploadForm: &UploadForm) -> ApiResult<String> {
    let requestedName = uploadForm.getTextField(StoredField::Name.getText()).unwrap_or_default();
    if requestedName.chars().count() > Limit::NameCharacters.getCount() {
        return Err(ApiError::rejectInput(ErrorMessage::NameTooLong));
    }
    let trimmedName = requestedName.trim();
    if trimmedName.is_empty() {
        return Err(ApiError::rejectInput(ErrorMessage::StickerNameRequired));
    }
    Ok(trimmedName.to_owned())
}

/// Non-empty goods fields within their limits, stored for stage 4.
fn readGoodsSelection(uploadForm: &UploadForm) -> ApiResult<Map<String, Value>> {
    let mut goodsSelection = Map::new();
    for (goodsField, characterLimit) in GOODS_FIELDS {
        let fieldText = uploadForm.getTextField(goodsField.getText()).unwrap_or_default().trim();
        if fieldText.chars().count() > characterLimit.getCount() {
            return Err(ApiError::rejectInput(ErrorMessage::StickerOptionInvalid));
        }
        if !fieldText.is_empty() {
            goodsSelection.insert(goodsField.getText().to_owned(), Value::from(fieldText));
        }
    }
    Ok(goodsSelection)
}

/// `[x0, y0, x1, y1]` in 0..1 with each side at least 0.02.
fn parseCropBox(boxText: Option<&str>, defaultBox: [f64; 4]) -> ApiResult<[f64; 4]> {
    parseBoxCorners(boxText, defaultBox).ok_or(ApiError::rejectInput(ErrorMessage::StickerBoxInvalid))
}

/// The crop box rule shared with photo searches: `None` when invalid.
pub fn parseBoxCorners(boxText: Option<&str>, defaultBox: [f64; 4]) -> Option<[f64; 4]> {
    let boxText = match boxText {
        Some(boxText) => boxText,
        None => return Some(defaultBox),
    };
    let parsedBox: Vec<Value> = serde_json::from_str(boxText).ok()?;
    let corners: Vec<f64> = parsedBox.iter().filter_map(Value::as_f64).filter(|corner| (0.0..=1.0).contains(corner)).collect();
    let cropBox: [f64; 4] = corners.try_into().ok()?;
    let wideEnough = cropBox[2] - cropBox[0] >= MINIMUM_BOX_SIDE && cropBox[3] - cropBox[1] >= MINIMUM_BOX_SIDE;
    wideEnough.then_some(cropBox)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cropBoxFollowsThePythonRules() {
        assert_eq!(parseCropBox(None, DEFAULT_STICKER_BOX).unwrap(), DEFAULT_STICKER_BOX);
        assert_eq!(parseCropBox(Some("[0, 0.1, 1, 0.9]"), DEFAULT_PREVIEW_BOX).unwrap(), [0.0, 0.1, 1.0, 0.9]);
        for badBox in ["[0,0,1]", "[0,0,1,1.5]", "[0.5,0,0.51,1]", "[true,0,1,1]", "nope", "[\"0\",0,1,1]", "[0.9,0,0.1,1]"] {
            assert!(parseCropBox(Some(badBox), DEFAULT_STICKER_BOX).is_err(), "{badBox} should be rejected");
        }
    }
}
