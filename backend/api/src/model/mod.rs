//! Model layer: domain data with private fields, getters and named setters.

pub mod asset;
pub mod diary;
pub mod ml_job;
pub mod page_address;
pub mod safe;
pub mod sticker_order;
pub mod upload_form;
pub mod user;

pub use asset::Asset;
pub use diary::Diary;
pub use ml_job::MlJob;
pub use page_address::{BookReference, PageAddress};
pub use safe::Safe;
pub use sticker_order::StickerOrder;
pub use upload_form::UploadForm;
pub use user::User;
