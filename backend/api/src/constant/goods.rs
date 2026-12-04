//! Fixed strings and limits of goods: barcodes, product links, photo
//! searches through the Python search service, and the goods a collector
//! links to a sticker.

/// Keys of goods JSON (responses, `sticker_goods.snapshot`, search bodies).
#[derive(Clone, Copy, Debug)]
pub enum GoodsKey {
    Barcode,
    Item,
    LookupSource,
    ExternalLookup,
    ConfirmationSearchId,
    Title,
    Url,
    Source,
    ConfirmedByUser,
    MatchMethod,
    ConfirmedAt,
    ProductId,
    Affiliate,
    ProductImageUrl,
    Provider,
    Items,
    Identifier,
    State,
    Guidance,
    Message,
    Detail,
    Cached,
    ImageData,
    Similarity,
    Photo,
    Query,
    Code,
    Box,
}

/// Keys in the same order as the variants above.
const GOODS_KEY_TEXTS: [&str; 28] = [
    "barcode", // Barcode
    "item", // Item
    "lookup_source", // LookupSource
    "external_lookup", // ExternalLookup
    "confirmation_search_id", // ConfirmationSearchId
    "title", // Title
    "url", // Url
    "source", // Source
    "confirmed_by_user", // ConfirmedByUser
    "match_method", // MatchMethod
    "confirmed_at", // ConfirmedAt
    "product_id", // ProductId
    "affiliate", // Affiliate
    "product_image_url", // ProductImageUrl
    "provider", // Provider
    "items", // Items
    "id", // Identifier
    "state", // State
    "guidance", // Guidance
    "message", // Message
    "detail", // Detail
    "cached", // Cached
    "image_data", // ImageData
    "similarity", // Similarity
    "photo", // Photo
    "query", // Query
    "code", // Code
    "box", // Box
];

impl GoodsKey {
    pub const fn getText(self) -> &'static str {
        GOODS_KEY_TEXTS[self as usize]
    }
}

/// Where a barcode answer came from (`lookup_source`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LookupSource {
    Personal,
    Catalog,
    Seed,
    UpcItemDb,
    UpcItemDbCached,
    UpcItemDbLive,
}

impl LookupSource {
    pub const fn getText(self) -> &'static str {
        match self {
            LookupSource::Personal => "personal",
            LookupSource::Catalog => "catalog",
            LookupSource::Seed => "seed",
            LookupSource::UpcItemDb => "upcitemdb",
            LookupSource::UpcItemDbCached => "upcitemdb_cached",
            LookupSource::UpcItemDbLive => "upcitemdb_live",
        }
    }
}

/// The search service's barcode answer (`state`), also `external_lookup`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ExternalLookup {
    Found,
    NotFound,
    RateLimited,
    Unavailable,
}

impl ExternalLookup {
    pub const fn getText(self) -> &'static str {
        match self {
            ExternalLookup::Found => "found",
            ExternalLookup::NotFound => "not_found",
            ExternalLookup::RateLimited => "rate_limited",
            ExternalLookup::Unavailable => "unavailable",
        }
    }

    pub fn parseText(stateText: &str) -> Self {
        let knownStates = [ExternalLookup::Found, ExternalLookup::NotFound, ExternalLookup::RateLimited];
        knownStates.into_iter().find(|state| state.getText() == stateText).unwrap_or(ExternalLookup::Unavailable)
    }
}

/// How the collector chose the goods (`match_method`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MatchMethod {
    Manual,
    Recommendation,
}

impl MatchMethod {
    pub const fn getText(self) -> &'static str {
        match self {
            MatchMethod::Manual => "manual",
            MatchMethod::Recommendation => "user_selected_recommendation",
        }
    }
}

/// `goods_searches.state`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SearchState {
    Running,
    Completed,
    Failed,
}

impl SearchState {
    pub const fn getText(self) -> &'static str {
        match self {
            SearchState::Running => "running",
            SearchState::Completed => "completed",
            SearchState::Failed => "failed",
        }
    }
}

/// Fixed goods texts: sources, the search guidance and service paths.
#[derive(Clone, Copy, Debug)]
pub enum GoodsText {
    PersonalSource,
    CatalogSource,
    ManualTitle,
    ManualSource,
    UpcSource,
    UpcProvider,
    UpcCandidatePrefix,
    UpcPagePrefix,
    NaverSearchPrefix,
    Guidance,
    SearchFailed,
    SearchUnreachable,
    BarcodePath,
    SearchPath,
    HttpsScheme,
}

/// Texts in the same order as the variants above.
const GOODS_TEXTS: [&str; 15] = [
    "내가 연결한 굿즈", // PersonalSource
    "굿모닝 상품 DB", // CatalogSource
    "직접 연결한 굿즈", // ManualTitle
    "직접 연결", // ManualSource
    "UPCitemdb", // UpcSource
    "upcitemdb", // UpcProvider
    "upcitemdb-", // UpcCandidatePrefix
    "https://www.upcitemdb.com/upc/", // UpcPagePrefix
    "https://search.shopping.naver.com/search/all?query=", // NaverSearchPrefix
    "찾는 굿즈가 없다면 아직 검색 목록에 없거나 사진에서 특징이 잘 보이지 않았을 수 있어요. 더 정확하게 찾고 스티커를 만들 수 있도록 밝은 곳에서 굿즈가 화면에 크게 나오게 선명하게 찍어 주세요. 상품명·캐릭터명을 함께 입력하거나 상품 링크를 직접 연결할 수도 있어요.", // Guidance
    "상품을 찾지 못했어요. 다시 시도해 주세요.", // SearchFailed
    "상품 검색 서버에 연결하지 못했어요. 잠시 후 다시 시도하거나 링크를 직접 연결해 주세요.", // SearchUnreachable
    "/barcode", // BarcodePath
    "/search", // SearchPath
    "https", // HttpsScheme
];

impl GoodsText {
    pub const fn getText(self) -> &'static str {
        GOODS_TEXTS[self as usize]
    }
}

/// Numeric limits of goods.
#[derive(Clone, Copy, Debug)]
pub enum GoodsLimit {
    GtinDigits,
    ShortBarcodeDigits,
    LongBarcodeShortest,
    LookupTimeoutSeconds,
    SearchTimeoutSeconds,
    SearchConcurrency,
    SearchResultDays,
    QueryCharacters,
    SearchThumbnailSide,
    SearchJpegQuality,
    PresentationProducts,
    LinkCharacters,
    ExternalTitleCharacters,
    HttpsPort,
    CheckDigitWeight,
    CheckDigitModulus,
}

/// Values in the same order as the variants above.
const GOODS_LIMIT_VALUES: [i64; 16] = [
    14, // GtinDigits
    8, // ShortBarcodeDigits
    12, // LongBarcodeShortest
    10, // LookupTimeoutSeconds
    300, // SearchTimeoutSeconds
    2, // SearchConcurrency
    1, // SearchResultDays
    80, // QueryCharacters
    640, // SearchThumbnailSide
    90, // SearchJpegQuality
    100, // PresentationProducts
    2048, // LinkCharacters
    300, // ExternalTitleCharacters
    443, // HttpsPort
    3, // CheckDigitWeight
    10, // CheckDigitModulus
];

impl GoodsLimit {
    pub const fn getValue(self) -> i64 {
        GOODS_LIMIT_VALUES[self as usize]
    }

    pub const fn getCount(self) -> usize {
        self.getValue() as usize
    }
}

/// Shops a collector may link goods to directly (and their subdomains).
pub const PRODUCT_HOSTS: [&str; 14] = [
    "naver.com", "coupang.com", "coupa.ng", "pokemonstore.co.kr", "daewonshop.com", "apppokemon.com", "amiami.com",
    "goodsmile.com", "suruga-ya.jp", "pokemoncenter-online.com", "gashapon.jp", "koreannet.or.kr", "chiikawamarket.jp", "bandainamco-am.co.jp",
];

/// Hosts a UPCitemdb product photo may come from.
pub const IMAGE_HOSTS: [&str; 6] = [
    "c1.neweggimages.com", "i5.walmartimages.com", "images10.newegg.com", "img.shop.com", "tshop.r10s.com",
    "www.entertainmentearth.com",
];

/// Keys a photo-search candidate loses when it becomes linked goods.
pub const DROPPED_CANDIDATE_KEYS: [GoodsKey; 2] = [GoodsKey::ImageData, GoodsKey::Similarity];
