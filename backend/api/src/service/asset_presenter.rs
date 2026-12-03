//! The JSON shapes the app reads for assets and jobs.

use chrono::{DateTime, SecondsFormat, Utc};
use serde_json::{Value, json};

use crate::constant::{AssetFile, AssetKind, ResponseField, StickerEngine};
use crate::model::{Asset, MlJob};

/// `{id, name, kind, engine, created, metadata, thumbnail, model}`.
pub fn presentAsset(asset: &Asset, hasModel: bool) -> Value {
    let modelPath = (hasModel && asset.getAssetKind() == AssetKind::Sticker.getText())
        .then(|| formatAssetPath(asset.getAssetId(), AssetFile::StickerModel));
    json!({
        ResponseField::Identifier.getText(): asset.getAssetId(),
        ResponseField::Name.getText(): asset.getAssetName(),
        ResponseField::Kind.getText(): asset.getAssetKind(),
        ResponseField::Engine.getText(): presentEngine(asset),
        ResponseField::Created.getText(): formatTimestamp(asset.getCreatedAt()),
        ResponseField::Metadata.getText(): asset.getAssetMetadata(),
        ResponseField::Thumbnail.getText(): formatAssetPath(asset.getAssetId(), AssetFile::StickerImage),
        ResponseField::Model.getText(): modelPath,
    })
}

/// An asset in the bin: the asset shape plus `deleted_at`.
pub fn presentTrashedAsset(asset: &Asset, hasModel: bool) -> Value {
    let mut presented = presentAsset(asset, hasModel);
    let deletedAt = asset.getTrashedAt().map(formatTimestamp);
    if let Some(fields) = presented.as_object_mut() {
        fields.insert(ResponseField::DeletedAt.getText().to_owned(), json!(deletedAt));
    }
    presented
}

/// `{id, name, state, progress, message, asset_id, created}`.
pub fn presentJob(mlJob: &MlJob) -> Value {
    json!({
        ResponseField::Identifier.getText(): mlJob.getJobId().simple().to_string(),
        ResponseField::Name.getText(): mlJob.getJobName(),
        ResponseField::State.getText(): mlJob.getJobState(),
        ResponseField::Progress.getText(): mlJob.getJobProgress(),
        ResponseField::Message.getText(): mlJob.getProgressMessage(),
        ResponseField::AssetId.getText(): mlJob.getStickerId(),
        ResponseField::Created.getText(): formatTimestamp(mlJob.getCreatedAt()),
    })
}

/// ISO 8601 with microseconds and `+00:00`, like Python's `isoformat()`.
pub fn formatTimestamp(timestamp: DateTime<Utc>) -> String {
    timestamp.to_rfc3339_opts(SecondsFormat::Micros, false)
}

fn formatAssetPath(assetId: &str, assetFile: AssetFile) -> String {
    format!("/files/{assetId}/{}", assetFile.getText())
}

/// Samples are stored as `sample`; the app recognises them as `sam3d-sample`.
fn presentEngine(asset: &Asset) -> &str {
    if asset.isSample() {
        return StickerEngine::SampleShownToApp.getText();
    }
    asset.getEngineName()
}
