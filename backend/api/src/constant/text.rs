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
    StickerFinish,
    SafeColor,
    SafeSize,
}

impl DefaultText {
    pub const fn getText(self) -> &'static str {
        match self {
            DefaultText::DiaryTitle => "나의 수집 다이어리",
            DefaultText::StickerFinish => "sticker",
            DefaultText::SafeColor => "mint",
            DefaultText::SafeSize => "large",
        }
    }
}

/// Values a page document may use for safe styling and asset parts.
pub const SAFE_COLORS: [&str; 4] = ["mint", "rose", "sky", "cream"];
pub const SAFE_SIZES: [&str; 3] = ["compact", "large", "wide"];
pub const ASSET_PARTS: [&str; 2] = ["model", "thumbnail"];

#[derive(Clone, Copy, Debug)]
pub enum EnvironmentName {
    DatabaseUrl,
    DataDirectory,
    ListenAddress,
    FrontendOrigins,
    MigrationsDirectory,
}

impl EnvironmentName {
    pub const fn getText(self) -> &'static str {
        match self {
            EnvironmentName::DatabaseUrl => "GOODMORNING_V2_DATABASE_URL",
            EnvironmentName::DataDirectory => "GOODMORNING_DATA",
            EnvironmentName::ListenAddress => "GOODMORNING_V2_LISTEN",
            EnvironmentName::FrontendOrigins => "GOODMORNING_FRONTEND_ORIGINS",
            EnvironmentName::MigrationsDirectory => "GOODMORNING_MIGRATIONS",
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
}

impl DefaultSetting {
    pub const fn getText(self) -> &'static str {
        match self {
            DefaultSetting::ListenAddress => "127.0.0.1:8790",
            DefaultSetting::DataDirectory => "data",
            DefaultSetting::FrontendOrigin => "https://niraaah.github.io",
            DefaultSetting::MigrationsDirectory => "backend/db/migrations",
            DefaultSetting::AccessKeyFile => "access.key",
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
            PolicyVersion::Current => "2026-11-27-v3",
        }
    }
}

/// Engines recorded on stickers; samples are readable by everyone.
#[derive(Clone, Copy, Debug)]
pub enum StickerEngine {
    Sample,
}

impl StickerEngine {
    pub const fn getText(self) -> &'static str {
        match self {
            StickerEngine::Sample => "sample",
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
}

impl ResponseField {
    pub const fn getText(self) -> &'static str {
        match self {
            ResponseField::Identifier => "id",
            ResponseField::Title => "title",
            ResponseField::Key => "key",
            ResponseField::Saved => "saved",
            ResponseField::Kind => "kind",
            ResponseField::ProfileReady => "profile_ready",
            ResponseField::Token => "token",
            ResponseField::Status => "status",
            ResponseField::Engine => "engine",
            ResponseField::Detail => "detail",
        }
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
