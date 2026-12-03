//! Model layer: domain data with private fields, getters and named setters.

pub mod diary;
pub mod page_address;
pub mod safe;
pub mod user;

pub use diary::Diary;
pub use page_address::{BookReference, PageAddress};
pub use safe::Safe;
pub use user::User;
