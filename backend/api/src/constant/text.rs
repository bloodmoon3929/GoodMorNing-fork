//! Fixed strings that are not messages: token prefixes, page-key parts,
//! JSON field names, default names, environment variable names.

#[derive(Clone, Copy, Debug)]
pub enum TokenPart {
    BearerPrefix,
    VisitorPrefix,
    MemberPrefix,
    VisitorSignaturePrefix,
    VisitorOwnerPrefix,
}

impl TokenPart {
    pub const fn getText(self) -> &'static str {
        match self {
            TokenPart::BearerPrefix => "Bearer ",
            TokenPart::VisitorPrefix => "guest",
            TokenPart::MemberPrefix => "member.",
            TokenPart::VisitorSignaturePrefix => "guest:",
            TokenPart::VisitorOwnerPrefix => "guest-",
        }
    }
}

/// Parts of the page addresses the Flutter app uses.
#[derive(Clone, Copy, Debug)]
pub enum PageKeyPart {
    FirstPageOfFirstDiary,
    PagePrefix,
    BookPrefix,
    CoverSuffix,
    FirstDiaryCover,
    Safe,
    Separator,
}

impl PageKeyPart {
    pub const fn getText(self) -> &'static str {
        match self {
            PageKeyPart::FirstPageOfFirstDiary => "story:chiikawa",
            PageKeyPart::PagePrefix => "page:",
            PageKeyPart::BookPrefix => "book:",
            PageKeyPart::CoverSuffix => "cover",
            PageKeyPart::FirstDiaryCover => "diary-cover",
            PageKeyPart::Safe => "home-note",
            PageKeyPart::Separator => ":",
        }
    }
}

/// JSON field names inside page documents.
#[derive(Clone, Copy, Debug)]
pub enum PageField {
    Stickers,
    Photos,
    LegacyPhoto,
    Title,
    SafeStyle,
    SafeName,
    SafeColor,
    SafeSize,
    Finish,
    AttachmentReference,
    AssetReference,
    AssetPart,
}

impl PageField {
    pub const fn getText(self) -> &'static str {
        match self {
            PageField::Stickers => "items",
            PageField::Photos => "diaryLayout",
            PageField::LegacyPhoto => "photo",
            PageField::Title => "title",
            PageField::SafeStyle => "cabinetStyle",
            PageField::SafeName => "name",
            PageField::SafeColor => "color",
            PageField::SafeSize => "size",
            PageField::Finish => "finish",
            PageField::AttachmentReference => "__gmFile",
            PageField::AssetReference => "__gmAsset",
            PageField::AssetPart => "part",
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub enum DefaultText {
    DiaryTitle,
    CoverDesign,
    StickerFinish,
    SafeColor,
    SafeSize,
    PhotoName,
}

impl DefaultText {
    pub const fn getText(self) -> &'static str {
        match self {
            DefaultText::DiaryTitle => "나의 수집 다이어리",
            DefaultText::CoverDesign => "forest",
            DefaultText::StickerFinish => "sticker",
            DefaultText::SafeColor => "mint",
            DefaultText::SafeSize => "large",
            DefaultText::PhotoName => "나의 사진",
        }
    }
}

/// Values a page document may use for safe styling and asset parts.
pub const SAFE_COLORS: [&str; 4] = ["mint", "rose", "sky", "cream"];
/// Key of the cover design in a cover document and the diary list.
pub const COVER_DESIGN_FIELD: &str = "design";
/// Diary cover designs; the database checks the same list (0007).
pub const COVER_DESIGNS: [&str; 5] = ["forest", "berry", "navy", "kraft", "lavender"];
pub const SAFE_SIZES: [&str; 3] = ["compact", "large", "wide"];
pub const ASSET_PARTS: [&str; 2] = ["model", "thumbnail"];

#[derive(Clone, Copy, Debug)]
pub enum EnvironmentName {
    DatabaseUrl,
    DataDirectory,
    ListenAddress,
    FrontendOrigins,
    MigrationsDirectory,
    SampleImagesDirectory,
    MlWorkerUrl,
    SearchServiceUrl,
    DocsDirectory,
    SeedProducts,
}

impl EnvironmentName {
    pub const fn getText(self) -> &'static str {
        match self {
            EnvironmentName::DatabaseUrl => "GOODMORNING_V2_DATABASE_URL",
            EnvironmentName::DataDirectory => "GOODMORNING_DATA",
            EnvironmentName::ListenAddress => "GOODMORNING_V2_LISTEN",
            EnvironmentName::FrontendOrigins => "GOODMORNING_FRONTEND_ORIGINS",
            EnvironmentName::MigrationsDirectory => "GOODMORNING_MIGRATIONS",
            EnvironmentName::SampleImagesDirectory => "GOODMORNING_SAMPLE_IMAGES",
            EnvironmentName::MlWorkerUrl => "GOODMORNING_ML_WORKER_URL",
            EnvironmentName::SearchServiceUrl => "GOODMORNING_SEARCH_SERVICE_URL",
            EnvironmentName::DocsDirectory => "GOODMORNING_DOCS",
            EnvironmentName::SeedProducts => "GOODMORNING_SEED_PRODUCTS",
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub enum DefaultSetting {
    ListenAddress,
    DataDirectory,
    FrontendOrigin,
    MigrationsDirectory,
    AccessKeyFile,
    SampleImagesDirectory,
    MlWorkerUrl,
    SearchServiceUrl,
    DocsDirectory,
    SeedProducts,
}

impl DefaultSetting {
    pub const fn getText(self) -> &'static str {
        match self {
            DefaultSetting::ListenAddress => "127.0.0.1:8790",
            DefaultSetting::DataDirectory => "data",
            DefaultSetting::FrontendOrigin => "https://niraaah.github.io",
            DefaultSetting::MigrationsDirectory => "backend/db/migrations",
            DefaultSetting::AccessKeyFile => "access.key",
            DefaultSetting::SampleImagesDirectory => "frontend/assets/samples",
            DefaultSetting::MlWorkerUrl => "http://127.0.0.1:8789",
            DefaultSetting::SearchServiceUrl => "http://127.0.0.1:8788",
            DefaultSetting::DocsDirectory => "docs",
            DefaultSetting::SeedProducts => "backend/server/goods/barcode_products.json",
        }
    }
}

/// What `/auth/me` reports for each kind of caller.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CallerKind {
    Visitor,
    Member,
}

impl CallerKind {
    pub const fn getText(self) -> &'static str {
        match self {
            CallerKind::Visitor => "guest",
            CallerKind::Member => "member",
        }
    }

    pub const fn getStoredText(self) -> &'static str {
        match self {
            CallerKind::Visitor => "visitor",
            CallerKind::Member => "member",
        }
    }
}

/// Terms/privacy version a member must have accepted (same as the Python API).
#[derive(Clone, Copy, Debug)]
pub enum PolicyVersion {
    Current,
}

impl PolicyVersion {
    pub const fn getText(self) -> &'static str {
        match self {
            PolicyVersion::Current => "2026-12-03-v4",
        }
    }
}

/// Engines recorded on stickers; samples are readable by everyone.
#[derive(Clone, Copy, Debug)]
pub enum StickerEngine {
    Sample,
    /// What the app expects to see for samples (`engine == 'sam3d-sample'`).
    SampleShownToApp,
    Photo,
    Gaussian,
}

impl StickerEngine {
    pub const fn getText(self) -> &'static str {
        match self {
            StickerEngine::Sample => "sample",
            StickerEngine::SampleShownToApp => "sam3d-sample",
            StickerEngine::Photo => "photo",
            StickerEngine::Gaussian => "sam2-gaussian",
        }
    }
}

/// Keys of JSON responses the Flutter app reads.
#[derive(Clone, Copy, Debug)]
pub enum ResponseField {
    Identifier,
    Title,
    Key,
    Saved,
    Kind,
    ProfileReady,
    Token,
    Status,
    Engine,
    Detail,
    Name,
    Created,
    Metadata,
    Thumbnail,
    Model,
    DeletedAt,
    Trashed,
    Restored,
    State,
    Progress,
    Message,
    AssetId,
    PreviewPng,
    FileType,
    PhotoReady,
    DepthReady,
    WorkerReady,
    Gpu,
}

/// Keys in the same order as the variants above.
const RESPONSE_FIELD_TEXTS: [&str; 28] = [
    "id", // Identifier
    "title", // Title
    "key", // Key
    "saved", // Saved
    "kind", // Kind
    "profile_ready", // ProfileReady
    "token", // Token
    "status", // Status
    "engine", // Engine
    "detail", // Detail
    "name", // Name
    "created", // Created
    "metadata", // Metadata
    "thumbnail", // Thumbnail
    "model", // Model
    "deleted_at", // DeletedAt
    "trashed", // Trashed
    "restored", // Restored
    "state", // State
    "progress", // Progress
    "message", // Message
    "asset_id", // AssetId
    "preview_png", // PreviewPng
    "type", // FileType
    "photo_ready", // PhotoReady
    "depth_ready", // DepthReady
    "worker_ready", // WorkerReady
    "gpu", // Gpu
];

impl ResponseField {
    pub const fn getText(self) -> &'static str {
        RESPONSE_FIELD_TEXTS[self as usize]
    }
}

/// Values reported by `/api/health`.
#[derive(Clone, Copy, Debug)]
pub enum HealthValue {
    Healthy,
    EngineName,
}

impl HealthValue {
    pub const fn getText(self) -> &'static str {
        match self {
            HealthValue::Healthy => "ok",
            HealthValue::EngineName => "goodmorning-rust-v2",
        }
    }
}
