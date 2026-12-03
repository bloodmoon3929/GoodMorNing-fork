use serde::Deserialize;
use serde_json::{Map, Value};
use uuid::Uuid;

use crate::constant::{GoodsField, GoodsKey};
use crate::model::UploadForm;

/// The goods a collector picked for a sticker, as sent (form fields of
/// `POST /api/stickers` or the body of `PUT /api/goods/assets/{id}/product`).
#[derive(Deserialize, Default, Clone, Debug)]
#[serde(deny_unknown_fields)]
pub struct GoodsChoice {
    #[serde(default, rename = "goods_search_id")]
    searchId: String,
    #[serde(default, rename = "goods_candidate_id")]
    candidateId: String,
    #[serde(default, rename = "goods_manual_url")]
    manualUrl: String,
    #[serde(default, rename = "goods_manual_title")]
    manualTitle: String,
    #[serde(default, rename = "goods_barcode")]
    barcode: String,
}

impl GoodsChoice {
    pub fn readUploadForm(uploadForm: &UploadForm) -> Self {
        let readField = |goodsField: GoodsField| uploadForm.getTextField(goodsField.getText()).unwrap_or_default().to_owned();
        Self {
            searchId: readField(GoodsField::SearchId),
            candidateId: readField(GoodsField::CandidateId),
            manualUrl: readField(GoodsField::ManualUrl),
            manualTitle: readField(GoodsField::ManualTitle),
            barcode: readField(GoodsField::Barcode),
        }
    }

    /// The trimmed value of one field.
    pub fn getField(&self, goodsField: GoodsField) -> &str {
        let fieldText = match goodsField {
            GoodsField::SearchId => &self.searchId,
            GoodsField::CandidateId => &self.candidateId,
            GoodsField::ManualUrl => &self.manualUrl,
            GoodsField::ManualTitle => &self.manualTitle,
            GoodsField::Barcode => &self.barcode,
        };
        fieldText.trim()
    }
}

/// Goods the collector confirmed, as stored in `sticker_goods.snapshot`,
/// `ml_jobs.input.goods` and shown as `metadata.goods`.
#[derive(Clone, Debug, PartialEq)]
pub struct ResolvedGoods {
    goodsSnapshot: Map<String, Value>,
}

impl ResolvedGoods {
    pub fn new(goodsSnapshot: Map<String, Value>) -> Self {
        Self { goodsSnapshot }
    }

    pub fn getSnapshot(&self) -> &Map<String, Value> {
        &self.goodsSnapshot
    }

    pub fn describeSnapshot(&self) -> Value {
        Value::Object(self.goodsSnapshot.clone())
    }

    /// The GTIN-14 the goods carry, if any.
    pub fn getGtin(&self) -> Option<&str> {
        self.goodsSnapshot.get(GoodsKey::Barcode.getText()).and_then(Value::as_str)
    }

    /// The catalog product the goods came from, if any.
    pub fn getProductId(&self) -> Option<Uuid> {
        let productText = self.goodsSnapshot.get(GoodsKey::ProductId.getText()).and_then(Value::as_str)?;
        Uuid::parse_str(productText).ok()
    }

    pub fn getMatchMethod(&self) -> &str {
        self.goodsSnapshot.get(GoodsKey::MatchMethod.getText()).and_then(Value::as_str).unwrap_or_default()
    }
}
