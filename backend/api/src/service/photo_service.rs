//! `POST /api/photos`: polaroid photos. A GIF keeps its animation as
//! `photo.gif` next to a still `sticker.png`.

use axum::http::StatusCode;
use chrono::Utc;
use serde_json::{Value, json};
use uuid::Uuid;

use crate::constant::{AssetFile, AssetKind, DefaultText, ErrorMessage, Limit, StickerEngine, StoredField};
use crate::error::{ApiError, ApiResult};
use crate::model::{Asset, UploadForm, User};
use crate::repository::{AssetRepository, FileStore};
use crate::service::asset_presenter::presentAsset;
use crate::service::image_rules::isGif;
use crate::service::upload_processing::{checkGifInBackground, convertToNormalizedPng};
use crate::state::AppState;

pub struct PhotoService<'state> {
    appState: &'state AppState,
    ownerId: Uuid,
}

impl<'state> PhotoService<'state> {
    pub fn new(appState: &'state AppState, caller: &User) -> Self {
        Self { appState, ownerId: caller.getUserId() }
    }

    /// Stores the photo and returns it in the asset shape (kind `photo`).
    pub async fn addPhoto(&self, uploadForm: &UploadForm) -> ApiResult<Value> {
        let photoName = readPhotoName(uploadForm)?;
        let photoBytes = uploadForm.getUploadedFile().ok_or(ApiError::rejectInput(ErrorMessage::PhotoRequired))?;
        let animated = isGif(photoBytes);
        let stillPng = convertToNormalizedPng(photoBytes.to_vec(), false, StatusCode::BAD_REQUEST).await?;
        if animated {
            checkGifInBackground(photoBytes.to_vec()).await?;
        }
        let photoId = Uuid::new_v4().simple().to_string();
        self.storePhotoFiles(&photoId, &stillPng, animated.then_some(photoBytes)).await?;
        let photoAsset = Asset::new(photoId, photoName, AssetKind::Photo.getText().to_owned(),
            StickerEngine::Photo.getText().to_owned(), Utc::now(), json!({}));
        AssetRepository::new(self.appState.getDatabasePool()).insertCreatedAsset(self.ownerId, &photoAsset).await?;
        Ok(presentAsset(&photoAsset, false))
    }

    async fn storePhotoFiles(&self, photoId: &str, stillPng: &[u8], animation: Option<&[u8]>) -> ApiResult<()> {
        let fileStore = FileStore::new(self.appState.getAppConfig().getDataDirectory());
        fileStore.writeAssetFile(photoId, AssetFile::StickerImage, stillPng).await?;
        if let Some(gifBytes) = animation {
            fileStore.writeAssetFile(photoId, AssetFile::AnimatedPhoto, gifBytes).await?;
        }
        Ok(())
    }
}

/// The given name (60 characters at most) or `나의 사진`.
fn readPhotoName(uploadForm: &UploadForm) -> ApiResult<String> {
    let requestedName = uploadForm.getTextField(StoredField::Name.getText()).unwrap_or_default();
    if requestedName.chars().count() > Limit::NameCharacters.getCount() {
        return Err(ApiError::rejectInput(ErrorMessage::NameTooLong));
    }
    let trimmedName = requestedName.trim();
    if trimmedName.is_empty() {
        return Ok(DefaultText::PhotoName.getText().to_owned());
    }
    Ok(trimmedName.to_owned())
}
