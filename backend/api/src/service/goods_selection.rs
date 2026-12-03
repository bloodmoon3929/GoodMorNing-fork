//! Which goods a collector linked, with the Python API's `selection()`
//! rules: a supported shop link (optionally with a barcode and title), a
//! barcode alone (found in their links, the catalog or the seed list), or
//! one candidate of their own photo search from the last day.

use chrono::Utc;
use serde_json::{Map, Value, json};
use uuid::Uuid;

use crate::constant::{
    DROPPED_CANDIDATE_KEYS, ErrorMessage, GoodsField, GoodsKey, GoodsText, LookupSource, MatchMethod,
};
use crate::error::{ApiError, ApiResult};
use crate::model::{GoodsChoice, ResolvedGoods};
use crate::repository::GoodsRepository;
use crate::repository::goods_repository::CatalogMatch;
use crate::service::goods_rules::{checkProductUrl, describeShoppingSearch, normalizeBarcode};
use crate::state::AppState;

/// The confirmed goods for `goodsChoice`, `None` when nothing was chosen,
/// or 422 with the rule that was broken.
pub async fn resolveGoodsChoice(appState: &AppState, userId: Uuid, goodsChoice: &GoodsChoice) -> ApiResult<Option<ResolvedGoods>> {
    let gtin = readChoiceBarcode(goodsChoice)?;
    let fromSearch = [GoodsField::SearchId, GoodsField::CandidateId].iter().any(|field| !goodsChoice.getField(*field).is_empty());
    if gtin.is_some() && fromSearch {
        return Err(ApiError::rejectInput(ErrorMessage::GoodsBarcodeOrCandidate));
    }
    if !goodsChoice.getField(GoodsField::ManualUrl).is_empty() {
        return resolveManualLink(goodsChoice, gtin, fromSearch).map(Some);
    }
    match gtin {
        Some(gtin) => return resolveBarcode(appState, userId, &gtin).await.map(Some),
        None if !fromSearch => return Ok(None),
        None => {}
    }
    resolveSearchCandidate(appState, userId, goodsChoice).await.map(Some)
}

fn readChoiceBarcode(goodsChoice: &GoodsChoice) -> ApiResult<Option<String>> {
    let barcodeText = goodsChoice.getField(GoodsField::Barcode);
    if barcodeText.is_empty() {
        return Ok(None);
    }
    normalizeBarcode(barcodeText).map(Some).map_err(ApiError::rejectInput)
}

/// A direct shop link; with a barcode the title is required.
fn resolveManualLink(goodsChoice: &GoodsChoice, gtin: Option<String>, fromSearch: bool) -> ApiResult<ResolvedGoods> {
    let linkUrl = checkProductUrl(goodsChoice.getField(GoodsField::ManualUrl)).map_err(ApiError::rejectInput)?;
    if fromSearch {
        return Err(ApiError::rejectInput(ErrorMessage::GoodsLinkOrRecommendation));
    }
    let manualTitle = goodsChoice.getField(GoodsField::ManualTitle);
    if gtin.is_some() && manualTitle.is_empty() {
        return Err(ApiError::rejectInput(ErrorMessage::GoodsBarcodeTitleRequired));
    }
    let shownTitle = Some(manualTitle).filter(|title| !title.is_empty()).unwrap_or(GoodsText::ManualTitle.getText());
    let mut goodsSnapshot = describeGoods(shownTitle, &linkUrl, GoodsText::ManualSource.getText());
    if let Some(gtin) = gtin {
        goodsSnapshot.insert(GoodsKey::Barcode.getText().to_owned(), json!(gtin));
    }
    Ok(confirmGoods(goodsSnapshot, MatchMethod::Manual))
}

async fn resolveBarcode(appState: &AppState, userId: Uuid, gtin: &str) -> ApiResult<ResolvedGoods> {
    let (_, mut goodsSnapshot) = findLocalGoods(appState, userId, gtin).await?
        .ok_or(ApiError::rejectInput(ErrorMessage::GoodsBarcodeUnknown))?;
    goodsSnapshot.insert(GoodsKey::Barcode.getText().to_owned(), json!(gtin));
    Ok(confirmGoods(goodsSnapshot, MatchMethod::Manual))
}

/// One candidate of the collector's completed search from the last day.
async fn resolveSearchCandidate(appState: &AppState, userId: Uuid, goodsChoice: &GoodsChoice) -> ApiResult<ResolvedGoods> {
    let expired = ApiError::rejectInput(ErrorMessage::GoodsSearchExpired);
    let searchId = Uuid::parse_str(goodsChoice.getField(GoodsField::SearchId)).map_err(|_| expired)?;
    let searchBody = GoodsRepository::new(appState.getDatabasePool()).findCompletedSearch(userId, searchId).await?
        .ok_or(ApiError::rejectInput(ErrorMessage::GoodsSearchExpired))?;
    let candidateId = goodsChoice.getField(GoodsField::CandidateId);
    let searchItems = searchBody.get(GoodsKey::Items.getText()).and_then(Value::as_array).cloned().unwrap_or_default();
    let mut candidate = searchItems.into_iter()
        .filter_map(|item| item.as_object().cloned())
        .find(|item| item.get(GoodsKey::Identifier.getText()).and_then(Value::as_str) == Some(candidateId))
        .ok_or(ApiError::rejectInput(ErrorMessage::GoodsCandidateMissing))?;
    for droppedKey in DROPPED_CANDIDATE_KEYS {
        candidate.remove(droppedKey.getText());
    }
    Ok(confirmGoods(candidate, MatchMethod::Recommendation))
}

fn confirmGoods(mut goodsSnapshot: Map<String, Value>, matchMethod: MatchMethod) -> ResolvedGoods {
    goodsSnapshot.insert(GoodsKey::ConfirmedByUser.getText().to_owned(), json!(true));
    goodsSnapshot.insert(GoodsKey::MatchMethod.getText().to_owned(), json!(matchMethod.getText()));
    goodsSnapshot.insert(GoodsKey::ConfirmedAt.getText().to_owned(), json!(Utc::now().timestamp()));
    ResolvedGoods::new(goodsSnapshot)
}

/// The goods for a GTIN without asking outside: the collector's own links,
/// then verified catalog products, then the seed list.
pub async fn findLocalGoods(appState: &AppState, userId: Uuid, gtin: &str) -> ApiResult<Option<(LookupSource, Map<String, Value>)>> {
    let goodsRepository = GoodsRepository::new(appState.getDatabasePool());
    if let Some(Value::Object(mut personalGoods)) = goodsRepository.findPersonalGoods(userId, gtin).await? {
        personalGoods.insert(GoodsKey::Source.getText().to_owned(), json!(GoodsText::PersonalSource.getText()));
        return Ok(Some((LookupSource::Personal, personalGoods)));
    }
    if let Some(catalogMatch) = goodsRepository.findCatalogGoods(gtin).await? {
        return Ok(Some((LookupSource::Catalog, describeCatalogGoods(catalogMatch))));
    }
    let seedProduct = appState.getSeedCatalog().findProduct(gtin);
    Ok(seedProduct.map(|seedProduct| (LookupSource::Seed, describeGoods(seedProduct.getTitle(), seedProduct.getUrl(), seedProduct.getSource()))))
}

/// A verified product; without a link of its own, a shopping search.
fn describeCatalogGoods((productId, title, linkUrl, affiliate): CatalogMatch) -> Map<String, Value> {
    let linkUrl = linkUrl.unwrap_or_else(|| describeShoppingSearch(&title));
    let mut catalogGoods = describeGoods(&title, &linkUrl, GoodsText::CatalogSource.getText());
    catalogGoods.insert(GoodsKey::ProductId.getText().to_owned(), json!(productId.to_string()));
    catalogGoods.insert(GoodsKey::Affiliate.getText().to_owned(), json!(affiliate.unwrap_or(false)));
    catalogGoods
}

/// `{title, url, source}`.
fn describeGoods(title: &str, linkUrl: &str, source: &str) -> Map<String, Value> {
    let mut goods = Map::new();
    goods.insert(GoodsKey::Title.getText().to_owned(), json!(title));
    goods.insert(GoodsKey::Url.getText().to_owned(), json!(linkUrl));
    goods.insert(GoodsKey::Source.getText().to_owned(), json!(source));
    goods
}
