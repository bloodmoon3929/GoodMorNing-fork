//! Constants layer: every string and magic number lives here as an enum.

pub mod limit;
pub mod message;
pub mod text;

pub use limit::{Limit, SECONDS_PER_DAY};
pub use message::ErrorMessage;
pub use text::{
    ASSET_PARTS, CallerKind, HealthValue, ResponseField, DefaultSetting, DefaultText, EnvironmentName, PageField,
    PageKeyPart, PolicyVersion, SAFE_COLORS, SAFE_SIZES, StickerEngine, TokenPart,
};
