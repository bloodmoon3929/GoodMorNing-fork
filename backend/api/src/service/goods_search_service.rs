//! Photo searches for goods (`/api/goods/searches`): the boxed part of the
//! photo goes to the Python search service in the background; the result
//! (or failure) is stored with the search guidance. At most two searches
//! run on the server and one per collector.

use std::sync::Arc;

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD as BASE64;
use image::DynamicImage;
use serde_json::{Map, Value, json};
use tokio::sync::OwnedSemaphorePermit;
use uuid::Uuid;

use crate::constant::{
    DEFAULT_PREVIEW_BOX, ErrorMessage, GoodsKey, GoodsLimit, GoodsText, ResponseField, SearchState, StoredField,
};
use crate::error::{ApiError, ApiResult};
use crate::model::{UploadForm, User};
use crate::repository::{GoodsRepository, SearchOutcome, SearchServiceClient};
use crate::service::image_rules::normalizeImage;
use crate::service::profile_rules::encodeJpeg;
use crate::service::sticker_job_service::parseBoxCorners;
use crate::state::AppState;

pub struct GoodsSearchService<'state> {
    appState: &'state AppState,
    userId: Uuid,
}

impl<'state> GoodsSearchService<'state> {
    pub fn new(appState: &'state AppState, caller: &User) -> Self {
        Self { appState, userId: caller.getUserId() }
    }

    /// Starts a search: `{id, state: "running"}`.
    pub async fn startSearch(&self, uploadForm: &UploadForm) -> ApiResult<Value> {
        let (searchQuery, cropBox) = readSearchRequest(uploadForm)?;
        let photoBytes = uploadForm.getUploadedFile().ok_or(ApiError::rejectInput(ErrorMessage::PhotoRequired))?.to_vec();
        let searchJpeg = tokio::task::spawn_blocking(move || prepareSearchPhoto(&photoBytes, cropBox)).await
            .map_err(|_| ApiError::reportFailure())?.map_err(ApiError::rejectUpload)?;
        let searchSlot = Arc::clone(self.appState.getSearchSlots()).try_acquire_owned()
            .map_err(|_| ApiError::throttle(ErrorMessage::GoodsSearchBusy))?;
        let searchId = GoodsRepository::new(self.appState.getDatabasePool()).startSearch(self.userId).await?
            .ok_or(ApiError::throttle(ErrorMessage::GoodsSearchRunning))?;
        tokio::spawn(runSearch(self.appState.clone(), searchId, (BASE64.encode(searchJpeg), searchQuery), searchSlot));
        Ok(json!({ ResponseField::Identifier.getText(): searchId.simple().to_string(), ResponseField::State.getText(): SearchState::Running.getText() }))
    }

    /// `{id, state, …body}` of the collector's own search, or 404.
    pub async fn readSearch(&self, searchText: &str) -> ApiResult<Value> {
        let missing = ApiError::reportMissing(ErrorMessage::GoodsSearchMissing);
        let searchId = Uuid::parse_str(searchText).map_err(|_| missing)?;
        let (searchState, searchBody) = GoodsRepository::new(self.appState.getDatabasePool()).readSearch(self.userId, searchId).await?
            .ok_or(ApiError::reportMissing(ErrorMessage::GoodsSearchMissing))?;
        let mut searchFields = Map::new();
        searchFields.insert(ResponseField::Identifier.getText().to_owned(), json!(searchText));
        searchFields.insert(ResponseField::State.getText().to_owned(), json!(searchState));
        searchFields.extend(searchBody.as_object().cloned().unwrap_or_default());
        Ok(Value::Object(searchFields))
    }
}

/// The query (at most 80 characters) and the box around the goods.
fn readSearchRequest(uploadForm: &UploadForm) -> ApiResult<(String, [f64; 4])> {
    let searchQuery = uploadForm.getTextField(GoodsKey::Query.getText()).unwrap_or_default().trim().to_owned();
    if searchQuery.chars().count() > GoodsLimit::QueryCharacters.getCount() {
        return Err(ApiError::rejectInput(ErrorMessage::InputInvalid));
    }
    let cropBox = parseBoxCorners(uploadForm.getTextField(StoredField::Box.getText()), DEFAULT_PREVIEW_BOX)
        .ok_or(ApiError::rejectInput(ErrorMessage::GoodsSearchBoxInvalid))?;
    Ok((searchQuery, cropBox))
}

/// Asks the search service and stores the outcome; the slot is freed when
/// this task ends.
async fn runSearch(appState: AppState, searchId: Uuid, (photoBase64, searchQuery): (String, String), searchSlot: OwnedSemaphorePermit) {
    let appConfig = appState.getAppConfig();
    let searchClient = SearchServiceClient::new(appState.getExternalClient(), appConfig.getSearchServiceUrl(), appConfig.getDataDirectory());
    let (searchState, mut resultFields) = match searchClient.searchPhoto(photoBase64, searchQuery).await {
        SearchOutcome::Completed(resultFields) => (SearchState::Completed, resultFields),
        SearchOutcome::Failed(message) => (SearchState::Failed, Map::from_iter([(GoodsKey::Message.getText().to_owned(), json!(message))])),
    };
    drop(searchSlot);
    resultFields.insert(GoodsKey::Guidance.getText().to_owned(), json!(GoodsText::Guidance.getText()));
    let stored = GoodsRepository::new(appState.getDatabasePool()).finishSearch(searchId, searchState, &Value::Object(resultFields)).await;
    if stored.is_err() {
        eprintln!("goods search result not stored");
    }
}

/// The boxed part of the upload as an RGB JPEG of at most 640×640.
fn prepareSearchPhoto(photoBytes: &[u8], cropBox: [f64; 4]) -> Result<Vec<u8>, ErrorMessage> {
    let normalizedImage = DynamicImage::ImageRgba8(normalizeImage(photoBytes, false)?);
    let (width, height) = (f64::from(normalizedImage.width()), f64::from(normalizedImage.height()));
    let (left, top) = ((cropBox[0] * width) as u32, (cropBox[1] * height) as u32);
    let (right, bottom) = ((cropBox[2] * width) as u32, (cropBox[3] * height) as u32);
    let croppedImage = normalizedImage.crop_imm(left, top, (right - left).max(1), (bottom - top).max(1));
    let thumbnailSide = GoodsLimit::SearchThumbnailSide.getValue() as u32;
    let fittedImage = match croppedImage.width().max(croppedImage.height()) > thumbnailSide {
        true => croppedImage.thumbnail(thumbnailSide, thumbnailSide),
        false => croppedImage,
    };
    encodeJpeg(&fittedImage.to_rgb8(), GoodsLimit::SearchJpegQuality.getValue() as u8).ok_or(ErrorMessage::InternalFailure)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::service::image_rules::encodePng;

    #[test]
    fn searchPhotoIsTheBoxedPartWithinLimits() {
        let photo = encodePng(&image::RgbaImage::from_pixel(1600, 800, image::Rgba([200, 30, 30, 255]))).unwrap();
        let jpeg = prepareSearchPhoto(&photo, [0.0, 0.0, 1.0, 1.0]).unwrap();
        assert_eq!(image::load_from_memory(&jpeg).unwrap().to_rgb8().dimensions(), (640, 320));
        let boxed = prepareSearchPhoto(&photo, [0.25, 0.5, 0.5, 1.0]).unwrap();
        assert_eq!(image::load_from_memory(&boxed).unwrap().to_rgb8().dimensions(), (400, 400));
        assert_eq!(prepareSearchPhoto(b"nope", [0.0, 0.0, 1.0, 1.0]), Err(ErrorMessage::PhotoUnreadable));
    }
}
