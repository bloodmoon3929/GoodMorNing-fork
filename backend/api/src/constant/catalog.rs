//! Fixed strings and limits of the product catalog: the management page
//! (`/admin/products.html`), the public presentation list and the CLI.

/// Keys of the catalog JSON requests and responses.
#[derive(Clone, Copy, Debug)]
pub enum CatalogField {
    ProductId,
    VariantId,
    Name,
    Maker,
    Description,
    State,
    Barcode,
    Url,
    Version,
    Variants,
    Items,
    More,
    Allowed,
    Retired,
    VerifiedTotal,
    Verified,
    Seed,
    Title,
    Before,
    After,
}

/// Keys in the same order as the variants above.
const CATALOG_FIELD_TEXTS: [&str; 20] = [
    "product_id", // ProductId
    "variant_id", // VariantId
    "name", // Name
    "maker", // Maker
    "description", // Description
    "state", // State
    "barcode", // Barcode
    "url", // Url
    "version", // Version
    "variants", // Variants
    "items", // Items
    "more", // More
    "allowed", // Allowed
    "retired", // Retired
    "verified_total", // VerifiedTotal
    "verified", // Verified
    "seed", // Seed
    "title", // Title
    "before", // Before
    "after", // After
];

impl CatalogField {
    pub const fn getText(self) -> &'static str {
        CATALOG_FIELD_TEXTS[self as usize]
    }
}

/// `products.status`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ProductStatus {
    Unverified,
    Verified,
    Retired,
}

impl ProductStatus {
    pub const fn getText(self) -> &'static str {
        match self {
            ProductStatus::Unverified => "unverified",
            ProductStatus::Verified => "verified",
            ProductStatus::Retired => "retired",
        }
    }

    /// The states the management page may save (retiring has its own route).
    pub fn parseEditableText(statusText: &str) -> Option<Self> {
        [ProductStatus::Unverified, ProductStatus::Verified].into_iter().find(|status| status.getText() == statusText)
    }
}

/// `product_history.action`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HistoryAction {
    Create,
    Update,
    Retire,
    Restore,
}

impl HistoryAction {
    pub const fn getText(self) -> &'static str {
        match self {
            HistoryAction::Create => "create",
            HistoryAction::Update => "update",
            HistoryAction::Retire => "retire",
            HistoryAction::Restore => "restore",
        }
    }
}

/// Fixed catalog texts.
#[derive(Clone, Copy, Debug)]
pub enum CatalogText {
    WriteLockKey,
    GrantCommand,
    ManualSource,
    LikeWildcard,
}

impl CatalogText {
    pub const fn getText(self) -> &'static str {
        match self {
            CatalogText::WriteLockKey => "goodmorning:catalog-management",
            CatalogText::GrantCommand => "grant-catalog-admin",
            CatalogText::ManualSource => "manual",
            CatalogText::LikeWildcard => "%",
        }
    }
}

/// Characters escaped in a `LIKE` pattern, with the escape character first.
pub const LIKE_SPECIAL_CHARACTERS: [char; 3] = ['\\', '%', '_'];

/// Numeric limits of the catalog management page.
#[derive(Clone, Copy, Debug)]
pub enum CatalogLimit {
    ListPage,
    OffsetLargest,
    QueryCharacters,
    NameCharacters,
    MakerCharacters,
    DescriptionCharacters,
    VariantCharacters,
    UrlCharacters,
}

impl CatalogLimit {
    pub const fn getValue(self) -> i64 {
        match self {
            CatalogLimit::ListPage => 50,
            CatalogLimit::OffsetLargest => 100_000,
            CatalogLimit::QueryCharacters => 120,
            CatalogLimit::NameCharacters => 300,
            CatalogLimit::MakerCharacters => 120,
            CatalogLimit::DescriptionCharacters => 2000,
            CatalogLimit::VariantCharacters => 100,
            CatalogLimit::UrlCharacters => 2048,
        }
    }

    pub const fn getCount(self) -> usize {
        self.getValue() as usize
    }
}
