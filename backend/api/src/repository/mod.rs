//! Repository layer: the only place that talks SQL, touches stored files or
//! calls the local AI worker.

pub mod asset_repository;
pub mod diary_repository;
pub mod file_store;
pub mod job_repository;
pub mod ml_worker_client;
pub mod page_file_repository;
pub mod page_repository;
pub mod reference_repository;
pub mod safe_repository;
pub mod trash_repository;
pub mod user_repository;

pub use asset_repository::AssetRepository;
pub use diary_repository::DiaryRepository;
pub use file_store::FileStore;
pub use job_repository::JobRepository;
pub use ml_worker_client::{MlWorkerClient, PreviewOutcome};
pub use page_file_repository::PageFileRepository;
pub use page_repository::{PageRepository, makeEmptyPageBody};
pub use reference_repository::ReferenceRepository;
pub use safe_repository::SafeRepository;
pub use trash_repository::TrashRepository;
pub use user_repository::UserRepository;
