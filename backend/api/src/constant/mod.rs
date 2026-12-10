//! Constants layer: every string and magic number lives here as an enum.

pub mod account;
pub mod asset;
pub mod catalog;
pub mod goods;
pub mod http;
pub mod legacy;
pub mod limit;
pub mod message;
pub mod radar;
pub mod social;
pub mod text;

pub use account::{
    AccountLimit, AccountText, AuthField, ProviderEndpoint, ProviderField, ProviderSettingName, SOCIAL_PROVIDERS,
    SocialProvider,
};
pub use catalog::{CatalogField, CatalogLimit, CatalogText, HistoryAction, LIKE_SPECIAL_CHARACTERS, ProductStatus};
pub use goods::{
    DROPPED_CANDIDATE_KEYS, ExternalLookup, GoodsKey, GoodsLimit, GoodsText, IMAGE_HOSTS, LookupSource, MatchMethod,
    PRODUCT_HOSTS, SearchState,
};
pub use asset::{
    AssetFile, AssetKind, AttachmentName, BackgroundMode, ContentType, FormField, GIF_SIGNATURES, GoodsField, GLB_SIGNATURE,
    HeaderText, JobKind, JobMessage, JobState, OwnershipOrigin, SAMPLE_STICKERS, SERVED_ASSET_FILES, StorageFolder,
    StoredField, TRUE_WORDS, WorkerAddress,
};
pub use legacy::{ImportLimit, ImportText, LEDGER_KEEP_DAYS, LedgerText, LegacyTable};
pub use limit::{DEFAULT_PREVIEW_BOX, DEFAULT_STICKER_BOX, Limit, MINIMUM_BOX_SIDE, SECONDS_PER_DAY, SECONDS_PER_HOUR};
pub use message::ErrorMessage;
pub use text::{
    ASSET_PARTS, CallerKind, HealthValue, ResponseField, DefaultSetting, DefaultText, EnvironmentName, PageField,
    COVER_DESIGN_FIELD, COVER_DESIGNS, PageKeyPart, PolicyVersion, SAFE_COLORS, SAFE_SIZES, StickerEngine, TokenPart,
};
pub use http::{
    PRAGMA_PATH_PREFIXES, SCHEME_SEPARATOR, SecurityHeaderValue, UNCACHED_PATH_PREFIXES, UNSERIALIZED_PATH, WEB_SCHEMES,
};
pub use radar::{
    ACCURACY_LIMIT_METERS, BAND_EDGES_METERS, COMPASS_SECTORS, COORDINATE_SCALE, DIRECTION_FLOOR_METERS,
    DIRECTION_MARGIN_METERS, EARTH_RADIUS_METERS, FULL_TURN_DEGREES, LATITUDE_LIMIT, LONGITUDE_LIMIT, NEARBY_METERS,
    NEIGHBOR_SEARCH_MARGIN,    RADAR_DURATIONS, RadarLimit, SECTOR_DEGREES, WATCH_KEY_LABEL,
};
pub use social::{
    CollectorPath, FriendshipStatus, PageItemField, RelationState, SAMPLE_PHOTO_EXTENSION, SAMPLE_PHOTO_SOURCES,
    SNAPSHOT_ROTATION_RULE, SNAPSHOT_SIZE_RULE, SNAPSHOT_X_RULE, SNAPSHOT_Y_RULE, SocialField, SocialLimit,
};
