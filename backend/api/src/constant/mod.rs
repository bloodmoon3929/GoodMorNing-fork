//! Constants layer: every string and magic number lives here as an enum.

pub mod asset;
pub mod limit;
pub mod message;
pub mod text;

pub use asset::{
    AssetFile, AssetKind, AttachmentName, BackgroundMode, ContentType, FormField, GIF_SIGNATURES, GoodsField, GLB_SIGNATURE,
    HeaderText, JobKind, JobMessage, JobState, OwnershipOrigin, SAMPLE_STICKERS, SERVED_ASSET_FILES, StorageFolder,
    StoredField, TRUE_WORDS, WorkerAddress,
};
pub use limit::{DEFAULT_PREVIEW_BOX, DEFAULT_STICKER_BOX, Limit, MINIMUM_BOX_SIDE, SECONDS_PER_DAY, SECONDS_PER_HOUR};
pub use message::ErrorMessage;
pub use text::{
    ASSET_PARTS, CallerKind, HealthValue, ResponseField, DefaultSetting, DefaultText, EnvironmentName, PageField,
    PageKeyPart, PolicyVersion, SAFE_COLORS, SAFE_SIZES, StickerEngine, TokenPart,
};
