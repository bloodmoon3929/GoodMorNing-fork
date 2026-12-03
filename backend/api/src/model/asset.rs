use chrono::{DateTime, Utc};
use serde_json::Value;

use crate::constant::{StickerEngine, StoredField};

/// One sticker or polaroid photo in a collector's treasure box, as seen by
/// that collector (`trashedAt` is their own bin time).
#[derive(Clone, Debug)]
pub struct Asset {
    assetId: String,
    assetName: String,
    assetKind: String,
    engineName: String,
    createdAt: DateTime<Utc>,
    assetMetadata: Value,
    trashedAt: Option<DateTime<Utc>>,
}

impl Asset {
    pub fn new(assetId: String, assetName: String, assetKind: String, engineName: String, createdAt: DateTime<Utc>, assetMetadata: Value) -> Self {
        Self { assetId, assetName, assetKind, engineName, createdAt, assetMetadata, trashedAt: None }
    }

    pub fn getAssetId(&self) -> &str {
        &self.assetId
    }

    pub fn getAssetName(&self) -> &str {
        &self.assetName
    }

    pub fn getAssetKind(&self) -> &str {
        &self.assetKind
    }

    pub fn getEngineName(&self) -> &str {
        &self.engineName
    }

    pub fn getCreatedAt(&self) -> DateTime<Utc> {
        self.createdAt
    }

    pub fn getAssetMetadata(&self) -> &Value {
        &self.assetMetadata
    }

    pub fn getTrashedAt(&self) -> Option<DateTime<Utc>> {
        self.trashedAt
    }

    /// Samples are shared with everyone and cannot be thrown away.
    pub fn isSample(&self) -> bool {
        self.engineName == StickerEngine::Sample.getText()
    }

    /// `metadata.goods` shows the viewer's own goods (`sticker_goods`) and
    /// nothing when they linked none, so owners never see each other's.
    pub fn showLinkedGoods(&mut self, linkedGoods: Option<Value>) {
        let metadataFields = match self.assetMetadata.as_object_mut() {
            Some(metadataFields) => metadataFields,
            None => return,
        };
        metadataFields.remove(StoredField::Goods.getText());
        if let Some(linkedGoods) = linkedGoods {
            metadataFields.insert(StoredField::Goods.getText().to_owned(), linkedGoods);
        }
    }

    pub fn markTrashed(&mut self, trashedAt: Option<DateTime<Utc>>) {
        self.trashedAt = trashedAt;
    }
}
