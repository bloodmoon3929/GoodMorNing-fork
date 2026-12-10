//! The treasure box (보물함) for one collector: list, bin, restore, files.

use axum::http::StatusCode;
use serde_json::{Value, json};
use uuid::Uuid;

use crate::constant::{AssetFile, ContentType, ErrorMessage, ResponseField};
use crate::error::{ApiError, ApiResult};
use crate::model::{Asset, User};
use crate::repository::{AssetRepository, FileStore, TrashRepository};
use crate::service::asset_presenter::{presentAsset, presentTrashedAsset};
use crate::service::file_rules::{isAssetIdentifier, parseServedAssetFile};
use crate::state::AppState;

pub struct AssetService<'state> {
    appState: &'state AppState,
    ownerId: Uuid,
}

impl<'state> AssetService<'state> {
    pub fn new(appState: &'state AppState, caller: &User) -> Self {
        Self { appState, ownerId: caller.getUserId() }
    }

    /// Own assets and the samples, newest first; the bin only when asked.
    pub async fn listAssets(&self, includeTrashed: bool) -> ApiResult<Value> {
        let assets = self.assets().listVisibleAssets(self.ownerId, includeTrashed).await?;
        let mut presentedAssets = Vec::with_capacity(assets.len());
        for asset in &assets {
            presentedAssets.push(presentAsset(asset, self.hasModel(asset).await));
        }
        Ok(Value::Array(presentedAssets))
    }

    pub async fn listTrash(&self) -> ApiResult<Value> {
        let assets = self.assets().listTrashedAssets(self.ownerId).await?;
        let mut presentedAssets = Vec::with_capacity(assets.len());
        for asset in &assets {
            presentedAssets.push(presentTrashedAsset(asset, self.hasModel(asset).await));
        }
        Ok(Value::Array(presentedAssets))
    }

    /// Bins an owned asset once the collector typed its exact name.
    pub async fn trashAsset(&self, assetId: &str, confirmedName: &str) -> ApiResult<Value> {
        let asset = self.findAccessibleAsset(assetId).await?;
        if asset.isSample() {
            return Err(ApiError::new(StatusCode::FORBIDDEN, ErrorMessage::SampleNotDeletable));
        }
        if confirmedName != asset.getAssetName() {
            return Err(ApiError::rejectInput(ErrorMessage::TrashNameMismatch));
        }
        self.assets().trashOwnedAsset(self.ownerId, assetId).await?;
        Ok(json!({ ResponseField::Trashed.getText(): true, ResponseField::Identifier.getText(): assetId }))
    }

    /// Renames one of the caller's assets (1~60 characters, trimmed).
    pub async fn renameAsset(&self, assetId: &str, requestedName: &str) -> ApiResult<Value> {
        let assetName = requestedName.trim();
        if assetName.is_empty() || assetName.chars().count() > 60 {
            return Err(ApiError::rejectInput(ErrorMessage::AssetNameInvalid));
        }
        let asset = self.findAccessibleAsset(assetId).await?;
        if asset.isSample() {
            return Err(ApiError::new(StatusCode::FORBIDDEN, ErrorMessage::SampleNotRenamable));
        }
        if !self.assets().renameOwnedAsset(self.ownerId, assetId, assetName).await? {
            return Err(ApiError::reportMissing(ErrorMessage::AssetNotFound));
        }
        Ok(json!({ ResponseField::Identifier.getText(): assetId, ResponseField::Name.getText(): assetName }))
    }

    pub async fn restoreAsset(&self, assetId: &str) -> ApiResult<Value> {
        self.findAccessibleAsset(assetId).await?;
        self.assets().restoreOwnedAsset(self.ownerId, assetId).await?;
        Ok(json!({ ResponseField::Restored.getText(): true, ResponseField::Identifier.getText(): assetId }))
    }

    pub async fn purgeAsset(&self, assetId: &str, confirmedName: &str) -> ApiResult<Value> {
        let asset = self.findAccessibleAsset(assetId).await?;
        if asset.isSample() {
            return Err(ApiError::new(StatusCode::FORBIDDEN, ErrorMessage::SampleNotDeletable));
        }
        if confirmedName != asset.getAssetName() {
            return Err(ApiError::rejectInput(ErrorMessage::TrashNameMismatch));
        }
        let repo = TrashRepository::new(self.appState.getDatabasePool());
        let orphaned = repo.purgeOwnedTrash(self.ownerId, assetId).await?
            .ok_or(ApiError::reportMissing(ErrorMessage::AssetNotFound))?;
        if orphaned {
            self.files().removeAssetDirectory(assetId).await?;
        }
        Ok(json!({ "deleted": true }))
    }

    /// A whitelisted file of an owned asset or sample; an animated polaroid
    /// answers `sticker.png` with its GIF.
    pub async fn readAssetFile(&self, assetId: &str, fileName: &str) -> ApiResult<(ContentType, Vec<u8>)> {
        let assetFile = parseServedAssetFile(fileName).filter(|_| isAssetIdentifier(assetId))
            .ok_or(ApiError::reportMissing(ErrorMessage::FileNotFound))?;
        let accessibleAsset = self.assets().findAccessibleAsset(self.ownerId, assetId).await?;
        accessibleAsset.ok_or(ApiError::reportMissing(ErrorMessage::FileNotFound))?;
        if assetFile == AssetFile::StickerImage {
            if let Some(gifBytes) = self.files().readAssetFile(assetId, AssetFile::AnimatedPhoto).await? {
                return Ok((ContentType::Gif, gifBytes));
            }
        }
        let fileBytes = self.files().readAssetFile(assetId, assetFile).await?;
        let fileBytes = fileBytes.ok_or(ApiError::reportMissing(ErrorMessage::FileNotFound))?;
        Ok((assetFile.getContentType(), fileBytes))
    }

    async fn findAccessibleAsset(&self, assetId: &str) -> ApiResult<Asset> {
        if !isAssetIdentifier(assetId) {
            return Err(ApiError::reportMissing(ErrorMessage::AssetNotFound));
        }
        let asset = self.assets().findAccessibleAsset(self.ownerId, assetId).await?;
        asset.ok_or(ApiError::reportMissing(ErrorMessage::AssetNotFound))
    }

    async fn hasModel(&self, asset: &Asset) -> bool {
        self.files().hasAssetFile(asset.getAssetId(), AssetFile::StickerModel).await
    }

    fn assets(&self) -> AssetRepository<'state> {
        AssetRepository::new(self.appState.getDatabasePool())
    }

    fn files(&self) -> FileStore<'state> {
        FileStore::new(self.appState.getAppConfig().getDataDirectory())
    }
}
