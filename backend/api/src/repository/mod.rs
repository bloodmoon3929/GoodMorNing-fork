//! Repository layer: the only place that talks SQL.

pub mod diary_repository;
pub mod page_repository;
pub mod reference_repository;
pub mod safe_repository;
pub mod user_repository;

pub use diary_repository::DiaryRepository;
pub use page_repository::{PageRepository, makeEmptyPageBody};
pub use reference_repository::ReferenceRepository;
pub use safe_repository::SafeRepository;
pub use user_repository::UserRepository;
