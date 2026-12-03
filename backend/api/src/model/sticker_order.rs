use serde_json::{Map, Value, json};

use crate::constant::{BackgroundMode, StickerEngine, StoredField};

/// A checked `POST /api/stickers` request: what the worker needs to make the
/// sticker. The goods start as the sent fields and are replaced by the
/// confirmed goods (empty when none) before the job is queued.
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

    /// The goods the collector confirmed, stored for the worker.
    pub fn confirmGoods(&mut self, confirmedGoods: Map<String, Value>) {
        self.goodsSelection = confirmedGoods;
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
