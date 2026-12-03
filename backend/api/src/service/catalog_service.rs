//! The product catalog: the management page for members listed in
//! `catalog_admins` (list, save with an optimistic `version`, retire), and
//! the public presentation list. Python's file of admin ids is replaced by
//! the table, filled with `goodmorning-api grant-catalog-admin <public id>`.

use serde_json::{Value, json};
use uuid::Uuid;

use crate::constant::{
    CatalogField, CatalogLimit, CatalogText, ErrorMessage, GoodsLimit, HistoryAction, LIKE_SPECIAL_CHARACTERS, ProductStatus,
};
use crate::error::{ApiError, ApiResult};
use crate::model::{CatalogFilter, CatalogProduct, CatalogProductForm, CatalogRetireForm, User};
use crate::repository::{CatalogRepository, CatalogTransaction};
use crate::service::goods_rules::{checkProductUrl, normalizeBarcode};
use crate::state::AppState;

pub struct CatalogService<'state> {
    appState: &'state AppState,
}

impl<'state> CatalogService<'state> {
    pub fn new(appState: &'state AppState) -> Self {
        Self { appState }
    }

    /// `{allowed}` for a member calling from a listed web origin.
    pub async fn describeAccess(&self, user: &User, origin: &str) -> ApiResult<Value> {
        let allowed = self.isManager(user, origin).await?;
        Ok(json!({ CatalogField::Allowed.getText(): allowed }))
    }

    /// One page of products: `{items, more}`.
    pub async fn listProducts(&self, user: &User, origin: &str, catalogFilter: &CatalogFilter) -> ApiResult<Value> {
        self.requireManager(user, origin).await?;
        let filterValid = catalogFilter.getQuery().chars().count() <= CatalogLimit::QueryCharacters.getCount()
            && (0..=CatalogLimit::OffsetLargest.getValue()).contains(&catalogFilter.getOffset());
        if !filterValid {
            return Err(ApiError::rejectInput(ErrorMessage::InputInvalid));
        }
        let likePattern = format!("{wildcard}{}{wildcard}", escapeLikePattern(catalogFilter.getQuery()), wildcard = CatalogText::LikeWildcard.getText());
        let mut catalogProducts = self.catalog().listProducts(&likePattern, catalogFilter.includesRetired(), catalogFilter.getOffset()).await?;
        let hasMore = catalogProducts.len() > CatalogLimit::ListPage.getCount();
        catalogProducts.truncate(CatalogLimit::ListPage.getCount());
        let items: Vec<Value> = catalogProducts.iter().map(presentCatalogProduct).collect();
        Ok(json!({ CatalogField::Items.getText(): items, CatalogField::More.getText(): hasMore }))
    }

    /// Creates a product, or edits (and possibly restores) the product
    /// `variant_id` when `version` still matches. Answers the saved row.
    pub async fn saveProduct(&self, user: &User, origin: &str, productForm: &CatalogProductForm) -> ApiResult<Value> {
        self.requireManager(user, origin).await?;
        let (gtin, linkUrl, productStatus) = checkProductForm(productForm)?;
        let mut catalogEdit = self.catalog().beginEdit().await?;
        let previousProduct = findEditedProduct(&mut catalogEdit, productForm).await?;
        let previousId = previousProduct.as_ref().map(CatalogProduct::getProductId);
        if catalogEdit.isGtinTaken(&gtin, previousId).await? {
            return Err(ApiError::reportConflict(ErrorMessage::CatalogBarcodeTaken));
        }
        let productId = writeProduct(&mut catalogEdit, previousId, productForm, (gtin, linkUrl, productStatus)).await?;
        let savedProduct = catalogEdit.findProduct(productId).await?.ok_or_else(ApiError::reportFailure)?;
        recordProductHistory(&mut catalogEdit, user.getUserId(), previousProduct.as_ref(), &savedProduct).await?;
        catalogEdit.commitEdit().await?;
        Ok(presentCatalogProduct(&savedProduct))
    }

    /// Retires a product once its exact name is typed: `{retired: true}`.
    pub async fn retireProduct(&self, user: &User, origin: &str, retireForm: &CatalogRetireForm) -> ApiResult<Value> {
        self.requireManager(user, origin).await?;
        let mut catalogEdit = self.catalog().beginEdit().await?;
        let previousProduct = findVersionedProduct(&mut catalogEdit, retireForm.getVariantId(), Some(retireForm.getVersion())).await?;
        if retireForm.getConfirmName() != previousProduct.getTitle() {
            return Err(ApiError::rejectInput(ErrorMessage::CatalogRetireNameMismatch));
        }
        catalogEdit.retireProduct(previousProduct.getProductId()).await?;
        let retiredProduct = catalogEdit.findProduct(previousProduct.getProductId()).await?.ok_or_else(ApiError::reportFailure)?;
        let snapshot = describeHistory(Some(&previousProduct), &retiredProduct);
        catalogEdit.recordHistory(previousProduct.getProductId(), user.getUserId(), HistoryAction::Retire, &snapshot).await?;
        catalogEdit.commitEdit().await?;
        Ok(json!({ CatalogField::Retired.getText(): true }))
    }

    /// The public list: verified products with barcodes (first 100 by
    /// title) and the seed products.
    pub async fn presentCatalog(&self) -> ApiResult<Value> {
        let (verifiedTotal, verifiedRows) = self.catalog().listVerifiedBarcodes(GoodsLimit::PresentationProducts.getValue()).await?;
        let verified: Vec<Value> = verifiedRows.iter()
            .map(|(title, gtin)| json!({ CatalogField::Title.getText(): title, CatalogField::Barcode.getText(): gtin }))
            .collect();
        let seed: Vec<Value> = self.appState.getSeedCatalog().getProducts().iter()
            .map(|seedProduct| json!({ CatalogField::Title.getText(): seedProduct.getTitle(), CatalogField::Barcode.getText(): seedProduct.getGtin() }))
            .collect();
        Ok(json!({ CatalogField::VerifiedTotal.getText(): verifiedTotal, CatalogField::Verified.getText(): verified, CatalogField::Seed.getText(): seed }))
    }

    /// Listed origin (403), member (403), then the admin table.
    async fn isManager(&self, user: &User, origin: &str) -> ApiResult<bool> {
        if !self.appState.getAppConfig().isAllowedOrigin(origin) {
            return Err(ApiError::forbid(ErrorMessage::CatalogOriginRequired));
        }
        if !user.isMember() {
            return Err(ApiError::forbid(ErrorMessage::CatalogMembersOnly));
        }
        Ok(self.catalog().isCatalogAdmin(user.getUserId()).await?)
    }

    async fn requireManager(&self, user: &User, origin: &str) -> ApiResult<()> {
        let allowed = self.isManager(user, origin).await?;
        allowed.then_some(()).ok_or(ApiError::forbid(ErrorMessage::CatalogAdminOnly))
    }

    fn catalog(&self) -> CatalogRepository<'state> {
        CatalogRepository::new(self.appState.getDatabasePool())
    }
}

/// Field limits, GTIN, shop link and state: (gtin, link, state).
fn checkProductForm(productForm: &CatalogProductForm) -> ApiResult<(String, String, ProductStatus)> {
    let withinLimits = isFormWithinLimits(productForm);
    let productStatus = ProductStatus::parseEditableText(productForm.getState()).filter(|_| withinLimits)
        .ok_or(ApiError::rejectInput(ErrorMessage::InputInvalid))?;
    let gtin = normalizeBarcode(productForm.getBarcode()).map_err(ApiError::rejectInput)?;
    let linkUrl = match productForm.getUrl().is_empty() {
        true => String::new(),
        false => checkProductUrl(productForm.getUrl()).map_err(ApiError::rejectInput)?,
    };
    Ok((gtin, linkUrl, productStatus))
}

fn isFormWithinLimits(productForm: &CatalogProductForm) -> bool {
    [
        (productForm.getName(), 1, CatalogLimit::NameCharacters),
        (productForm.getMaker(), 0, CatalogLimit::MakerCharacters),
        (productForm.getDescription(), 0, CatalogLimit::DescriptionCharacters),
        (productForm.getVariantId(), 0, CatalogLimit::VariantCharacters),
        (productForm.getUrl(), 0, CatalogLimit::UrlCharacters),
    ].iter().all(|(fieldText, shortest, longest)| (*shortest..=longest.getCount()).contains(&fieldText.chars().count()))
}

/// Inserts or updates the product, then its barcode and link.
async fn writeProduct(catalogEdit: &mut CatalogTransaction, previousId: Option<Uuid>, productForm: &CatalogProductForm, (gtin, linkUrl, productStatus): (String, String, ProductStatus)) -> ApiResult<Uuid> {
    let productId = match previousId {
        Some(productId) => productId,
        None => catalogEdit.insertProduct(productForm, productStatus).await?,
    };
    if previousId.is_some() {
        catalogEdit.updateProduct(productId, productForm, productStatus).await?;
    }
    catalogEdit.replaceBarcodeAndLink(productId, &gtin, &linkUrl).await?;
    Ok(productId)
}

/// The product being edited, or `None` for a new one (which must not
/// carry a version).
async fn findEditedProduct(catalogEdit: &mut CatalogTransaction, productForm: &CatalogProductForm) -> ApiResult<Option<CatalogProduct>> {
    if productForm.getVariantId().is_empty() {
        return match productForm.getVersion() {
            Some(_) => Err(ApiError::rejectInput(ErrorMessage::CatalogNewWithVersion)),
            None => Ok(None),
        };
    }
    findVersionedProduct(catalogEdit, productForm.getVariantId(), productForm.getVersion()).await.map(Some)
}

/// The locked product: 404 when unknown, 409 when the version moved on.
async fn findVersionedProduct(catalogEdit: &mut CatalogTransaction, variantId: &str, version: Option<i64>) -> ApiResult<CatalogProduct> {
    let missing = ApiError::reportMissing(ErrorMessage::CatalogProductMissing);
    let productId = Uuid::parse_str(variantId).map_err(|_| missing)?;
    let catalogProduct = catalogEdit.findProduct(productId).await?.ok_or(ApiError::reportMissing(ErrorMessage::CatalogProductMissing))?;
    if version != Some(i64::from(catalogProduct.getVersion())) {
        return Err(ApiError::reportConflict(ErrorMessage::CatalogVersionConflict));
    }
    Ok(catalogProduct)
}

async fn recordProductHistory(catalogEdit: &mut CatalogTransaction, editorId: Uuid, previousProduct: Option<&CatalogProduct>, savedProduct: &CatalogProduct) -> ApiResult<()> {
    let historyAction = match previousProduct {
        None => HistoryAction::Create,
        Some(previous) if previous.isRetired() && !savedProduct.isRetired() => HistoryAction::Restore,
        Some(_) => HistoryAction::Update,
    };
    let snapshot = describeHistory(previousProduct, savedProduct);
    catalogEdit.recordHistory(savedProduct.getProductId(), editorId, historyAction, &snapshot).await?;
    Ok(())
}

/// `{before, after}` with product fields only.
fn describeHistory(previousProduct: Option<&CatalogProduct>, savedProduct: &CatalogProduct) -> Value {
    json!({
        CatalogField::Before.getText(): previousProduct.map(describeProductFields),
        CatalogField::After.getText(): describeProductFields(savedProduct),
    })
}

fn describeProductFields(catalogProduct: &CatalogProduct) -> Value {
    json!({
        CatalogField::Name.getText(): catalogProduct.getTitle(),
        CatalogField::Maker.getText(): catalogProduct.getBrand(),
        CatalogField::Description.getText(): catalogProduct.getDescription(),
        CatalogField::Barcode.getText(): catalogProduct.getGtin(),
        CatalogField::Url.getText(): catalogProduct.getLinkUrl(),
        CatalogField::State.getText(): catalogProduct.getStatus(),
    })
}

/// The row the management page reads; `variant_id` is the product id.
fn presentCatalogProduct(catalogProduct: &CatalogProduct) -> Value {
    let mut presented = describeProductFields(catalogProduct);
    let productId = catalogProduct.getProductId().to_string();
    presented[CatalogField::ProductId.getText()] = json!(productId);
    presented[CatalogField::VariantId.getText()] = json!(productId);
    presented[CatalogField::Version.getText()] = json!(catalogProduct.getVersion());
    presented[CatalogField::Variants.getText()] = json!(catalogProduct.getBarcodeCount());
    presented
}

fn escapeLikePattern(searchText: &str) -> String {
    let escapeCharacter = LIKE_SPECIAL_CHARACTERS[0];
    searchText.chars().fold(String::new(), |mut escaped, character| {
        if LIKE_SPECIAL_CHARACTERS.contains(&character) {
            escaped.push(escapeCharacter);
        }
        escaped.push(character);
        escaped
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn likePatternsEscapeWildcards() {
        assert_eq!(escapeLikePattern("50%_off\\x"), "50\\%\\_off\\\\x");
        assert_eq!(escapeLikePattern("피카츄"), "피카츄");
    }
}
