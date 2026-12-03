//! The product catalog as the management page sees it: one row per product
//! with its first barcode and link, and the request bodies it sends.

use serde::Deserialize;
use uuid::Uuid;

use crate::constant::ProductStatus;

#[derive(Clone, Debug)]
pub struct CatalogProduct {
    productId: Uuid,
    title: String,
    brand: String,
    description: String,
    status: String,
    gtin: String,
    linkUrl: String,
    version: i32,
    barcodeCount: i64,
}

impl CatalogProduct {
    pub fn new(productId: Uuid, title: String, status: String, version: i32) -> Self {
        Self { productId, title, brand: String::new(), description: String::new(), status, gtin: String::new(), linkUrl: String::new(), version, barcodeCount: 0 }
    }

    pub fn describeDetails(&mut self, brand: String, description: String) {
        self.brand = brand;
        self.description = description;
    }

    pub fn attachBarcode(&mut self, gtin: String, linkUrl: String, barcodeCount: i64) {
        self.gtin = gtin;
        self.linkUrl = linkUrl;
        self.barcodeCount = barcodeCount;
    }

    pub fn getProductId(&self) -> Uuid {
        self.productId
    }

    pub fn getTitle(&self) -> &str {
        &self.title
    }

    pub fn getBrand(&self) -> &str {
        &self.brand
    }

    pub fn getDescription(&self) -> &str {
        &self.description
    }

    pub fn getStatus(&self) -> &str {
        &self.status
    }

    pub fn getGtin(&self) -> &str {
        &self.gtin
    }

    pub fn getLinkUrl(&self) -> &str {
        &self.linkUrl
    }

    pub fn getVersion(&self) -> i32 {
        self.version
    }

    pub fn getBarcodeCount(&self) -> i64 {
        self.barcodeCount
    }

    pub fn isRetired(&self) -> bool {
        self.status == ProductStatus::Retired.getText()
    }
}

/// `POST /api/admin/catalog/list`.
#[derive(Deserialize, Default)]
#[serde(deny_unknown_fields)]
pub struct CatalogFilter {
    #[serde(default)]
    query: String,
    #[serde(default, rename = "include_retired")]
    includeRetired: bool,
    #[serde(default)]
    offset: i64,
}

impl CatalogFilter {
    pub fn getQuery(&self) -> &str {
        self.query.trim()
    }

    pub fn includesRetired(&self) -> bool {
        self.includeRetired
    }

    pub fn getOffset(&self) -> i64 {
        self.offset
    }
}

/// `POST /api/admin/catalog/save`: a new product (no `variant_id`) or an
/// edit of the product `variant_id` at `version`.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CatalogProductForm {
    #[serde(default, rename = "variant_id")]
    variantId: String,
    #[serde(default)]
    version: Option<i64>,
    name: String,
    #[serde(default)]
    maker: String,
    #[serde(default)]
    description: String,
    barcode: String,
    #[serde(default)]
    url: String,
    #[serde(default = "describeDefaultState")]
    state: String,
}

fn describeDefaultState() -> String {
    ProductStatus::Unverified.getText().to_owned()
}

impl CatalogProductForm {
    pub fn getVariantId(&self) -> &str {
        self.variantId.trim()
    }

    pub fn getVersion(&self) -> Option<i64> {
        self.version
    }

    pub fn getName(&self) -> &str {
        self.name.trim()
    }

    pub fn getMaker(&self) -> &str {
        self.maker.trim()
    }

    pub fn getDescription(&self) -> &str {
        self.description.trim()
    }

    pub fn getBarcode(&self) -> &str {
        self.barcode.trim()
    }

    pub fn getUrl(&self) -> &str {
        self.url.trim()
    }

    pub fn getState(&self) -> &str {
        self.state.trim()
    }
}

/// `POST /api/admin/catalog/retire`.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CatalogRetireForm {
    #[serde(rename = "variant_id")]
    variantId: String,
    version: i64,
    #[serde(rename = "confirm_name")]
    confirmName: String,
}

impl CatalogRetireForm {
    pub fn getVariantId(&self) -> &str {
        self.variantId.trim()
    }

    pub fn getVersion(&self) -> i64 {
        self.version
    }

    pub fn getConfirmName(&self) -> &str {
        self.confirmName.trim()
    }
}
