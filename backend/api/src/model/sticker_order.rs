use serde_json::{Map, Value, json};

use crate::constant::{BackgroundMode, StickerEngine, StoredField};

/// A checked `POST /api/stickers` request: what the worker needs to make the
/// sticker. Goods fields are kept as sent; stage 4 resolves them.
#[derive(Clone, Debug)]
pub struct StickerOrder {
    stickerName: String,
    backgroundMode: BackgroundMode,
    cropBox: [f64; 4],
    goodsSelection: Map<String, Value>,
}

impl StickerOrder {
    pub fn new(stickerName: String, backgroundMode: BackgroundMode, cropBox: [f64; 4], goodsSelection: Map<String, Value>) -> Self {
        Self { stickerName, backgroundMode, cropBox, goodsSelection }
    }

    pub fn getStickerName(&self) -> &str {
        &self.stickerName
    }

    pub fn getBackgroundMode(&self) -> BackgroundMode {
        self.backgroundMode
    }

    pub fn getCropBox(&self) -> [f64; 4] {
        self.cropBox
    }

    pub fn getGoodsSelection(&self) -> &Map<String, Value> {
        &self.goodsSelection
    }

    /// The `ml_jobs.input` document the worker reads.
    pub fn describeJobInput(&self, assetId: &str, sourcePath: &str) -> Value {
        json!({
            StoredField::AssetId.getText(): assetId,
            StoredField::Name.getText(): self.stickerName,
            StoredField::Engine.getText(): StickerEngine::Gaussian.getText(),
            StoredField::Background.getText(): self.backgroundMode.getText(),
            StoredField::Box.getText(): self.cropBox,
            StoredField::Source.getText(): sourcePath,
            StoredField::Goods.getText(): self.goodsSelection,
        })
    }
}
