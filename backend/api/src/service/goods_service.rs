//! `GET /api/goods/barcodes/{code}` and
//! `PUT /api/goods/assets/{id}/product` for one collector.

use serde_json::{Map, Value, json};
use uuid::Uuid;

use crate::constant::{
    ErrorMessage, ExternalLookup, GoodsField, GoodsKey, GoodsLimit, GoodsText, Limit, LookupSource, ResponseField, StoredField,
};
use crate::error::{ApiError, ApiResult};
use crate::model::{GoodsChoice, User};
use crate::repository::{GoodsRepository, SearchServiceClient};
use crate::service::goods_rules::{filterPhotoUrl, normalizeBarcode};
use crate::service::goods_selection::{findLocalGoods, resolveGoodsChoice};
use crate::state::AppState;

/// Goods fields and their length limits (the Python `ProductLink` model).
pub const GOODS_FIELD_LIMITS: [(GoodsField, Limit); 5] = [
    (GoodsField::SearchId, Limit::GoodsSearchIdCharacters),
    (GoodsField::CandidateId, Limit::GoodsCandidateIdCharacters),
    (GoodsField::ManualUrl, Limit::GoodsUrlCharacters),
    (GoodsField::ManualTitle, Limit::GoodsTitleCharacters),
    (GoodsField::Barcode, Limit::GoodsBarcodeCharacters),
];

pub struct GoodsService<'state> {
    appState: &'state AppState,
    userId: Uuid,
}

impl<'state> GoodsService<'state> {
    pub fn new(appState: &'state AppState, caller: &User) -> Self {
        Self { appState, userId: caller.getUserId() }
    }

    /// Own links → verified catalog → seed list → a UPCitemdb answer from
    /// the last day → the search service (remembered for a day).
    pub async fn lookupBarcode(&self, rawCode: &str) -> ApiResult<Value> {
        let gtin = normalizeBarcode(rawCode).map_err(ApiError::rejectInput)?;
        if let Some((lookupSource, goodsItem)) = findLocalGoods(self.appState, self.userId, &gtin).await? {
            return Ok(json!({ GoodsKey::Barcode.getText(): gtin, GoodsKey::Item.getText(): goodsItem, GoodsKey::LookupSource.getText(): lookupSource.getText() }));
        }
        if let Some(rememberedAnswer) = self.findRememberedAnswer(&gtin).await? {
            return Ok(rememberedAnswer);
        }
        let searchClient = SearchServiceClient::new(self.appState.getExternalClient(), self.appState.getAppConfig().getSearchServiceUrl(), self.appState.getAppConfig().getDataDirectory());
        let externalAnswer = searchClient.lookupBarcode(rawCode.trim()).await;
        let lookupState = ExternalLookup::parseText(externalAnswer.get(GoodsKey::State.getText()).and_then(Value::as_str).unwrap_or_default());
        match readExternalItem(&externalAnswer, &gtin).filter(|_| lookupState == ExternalLookup::Found) {
            Some(externalItem) => self.rememberExternalItem(&gtin, externalItem, describeExternalSource(&externalAnswer)).await,
            None => Ok(describeMissingBarcode(&gtin, lookupState)),
        }
    }

    /// Links (or with no choice, unlinks) goods to an owned sticker that is
    /// not in the bin; answers the sticker's metadata as the caller sees it.
    pub async fn changeStickerGoods(&self, stickerId: &str, goodsChoice: &GoodsChoice) -> ApiResult<Value> {
        if !isChoiceWithinLimits(goodsChoice) {
            return Err(ApiError::rejectInput(ErrorMessage::InputInvalid));
        }
        let goodsRepository = GoodsRepository::new(self.appState.getDatabasePool());
        let stickerMetadata = goodsRepository.findEditableSticker(self.userId, stickerId).await?
            .ok_or(ApiError::reportMissing(ErrorMessage::EditableStickerMissing))?;
        let resolvedGoods = resolveGoodsChoice(self.appState, self.userId, goodsChoice).await?;
        goodsRepository.replaceStickerGoods(self.userId, stickerId, resolvedGoods.as_ref()).await?;
        let mut metadataFields = stickerMetadata.as_object().cloned().unwrap_or_default();
        metadataFields.remove(StoredField::Goods.getText());
        metadataFields.extend(resolvedGoods.map(|goods| (StoredField::Goods.getText().to_owned(), goods.describeSnapshot())));
        Ok(json!({ ResponseField::Metadata.getText(): metadataFields }))
    }

    async fn findRememberedAnswer(&self, gtin: &str) -> ApiResult<Option<Value>> {
        let remembered = GoodsRepository::new(self.appState.getDatabasePool()).findRecentBarcodeAnswer(self.userId, gtin).await?;
        Ok(remembered.map(|(searchId, answerBody)| describeRememberedAnswer(gtin, searchId, &answerBody, LookupSource::UpcItemDbCached)))
    }

    /// Stores the UPCitemdb item as a completed search (unless a parallel
    /// request already did) and answers with its confirmation id.
    async fn rememberExternalItem(&self, gtin: &str, externalItem: Map<String, Value>, lookupSource: LookupSource) -> ApiResult<Value> {
        if let Some(rememberedAnswer) = self.findRememberedAnswer(gtin).await? {
            return Ok(rememberedAnswer);
        }
        let answerBody = json!({
            GoodsKey::Provider.getText(): GoodsText::UpcProvider.getText(),
            GoodsKey::Barcode.getText(): gtin,
            GoodsKey::Items.getText(): [externalItem],
        });
        let searchId = GoodsRepository::new(self.appState.getDatabasePool()).saveBarcodeAnswer(self.userId, &answerBody).await?;
        Ok(describeRememberedAnswer(gtin, searchId, &answerBody, lookupSource))
    }
}

fn isChoiceWithinLimits(goodsChoice: &GoodsChoice) -> bool {
    GOODS_FIELD_LIMITS.iter().all(|(goodsField, characterLimit)| goodsChoice.getField(*goodsField).chars().count() <= characterLimit.getCount())
}

/// The candidate made from a found UPCitemdb item: same GTIN, a title,
/// and a UPCitemdb page link; the photo only from known hosts.
fn readExternalItem(externalAnswer: &Map<String, Value>, gtin: &str) -> Option<Map<String, Value>> {
    let externalItem = externalAnswer.get(GoodsKey::Item.getText())?.as_object()?;
    let readText = |goodsKey: GoodsKey| externalItem.get(goodsKey.getText()).and_then(Value::as_str);
    let title = readText(GoodsKey::Title)?.trim();
    let pageUrl = readText(GoodsKey::Url)?;
    if readText(GoodsKey::Barcode)? != gtin || title.is_empty() || !pageUrl.starts_with(GoodsText::UpcPagePrefix.getText()) {
        return None;
    }
    let photoUrl = readText(GoodsKey::ProductImageUrl).and_then(filterPhotoUrl);
    describeUpcCandidate(gtin, title, pageUrl, photoUrl)
}

fn describeUpcCandidate(gtin: &str, title: &str, pageUrl: &str, photoUrl: Option<String>) -> Option<Map<String, Value>> {
    let shortTitle: String = title.chars().take(GoodsLimit::ExternalTitleCharacters.getCount()).collect();
    let mut candidate = json!({
        GoodsKey::Identifier.getText(): format!("{}{gtin}", GoodsText::UpcCandidatePrefix.getText()),
        GoodsKey::Barcode.getText(): gtin, GoodsKey::Title.getText(): shortTitle,
        GoodsKey::Url.getText(): pageUrl, GoodsKey::Source.getText(): GoodsText::UpcSource.getText(),
    });
    if let Some(photoUrl) = photoUrl {
        candidate[GoodsKey::ProductImageUrl.getText()] = json!(photoUrl);
    }
    candidate.as_object().cloned()
}

/// `upcitemdb_cached` / `upcitemdb_live` from the service's `cached` flag.
fn describeExternalSource(externalAnswer: &Map<String, Value>) -> LookupSource {
    match externalAnswer.get(GoodsKey::Cached.getText()).and_then(Value::as_bool) {
        Some(true) => LookupSource::UpcItemDbCached,
        Some(false) => LookupSource::UpcItemDbLive,
        None => LookupSource::UpcItemDb,
    }
}

fn describeRememberedAnswer(gtin: &str, searchId: Uuid, answerBody: &Value, lookupSource: LookupSource) -> Value {
    let firstItem = answerBody.get(GoodsKey::Items.getText()).and_then(|items| items.get(0)).cloned().unwrap_or(Value::Null);
    json!({
        GoodsKey::Barcode.getText(): gtin,
        GoodsKey::Item.getText(): firstItem,
        GoodsKey::ConfirmationSearchId.getText(): searchId.simple().to_string(),
        GoodsKey::LookupSource.getText(): lookupSource.getText(),
    })
}

/// `{barcode, item: null, external_lookup}`; anything but "not found" or
/// "rate limited" is reported as unavailable.
fn describeMissingBarcode(gtin: &str, lookupState: ExternalLookup) -> Value {
    let reportedState = match lookupState {
        ExternalLookup::NotFound | ExternalLookup::RateLimited => lookupState,
        ExternalLookup::Found | ExternalLookup::Unavailable => ExternalLookup::Unavailable,
    };
    json!({ GoodsKey::Barcode.getText(): gtin, GoodsKey::Item.getText(): Value::Null, GoodsKey::ExternalLookup.getText(): reportedState.getText() })
}
