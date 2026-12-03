//! Repository layer: the only place that talks SQL, touches stored files or
//! calls the local AI worker.

pub mod account_repository;
pub mod asset_repository;
pub mod catalog_repository;
pub mod collector_repository;
pub mod diary_repository;
pub mod document_store;
pub mod erasure_repository;
pub mod file_store;
pub mod friendship_repository;
pub mod goods_repository;
pub mod job_repository;
pub mod ml_worker_client;
pub mod page_file_repository;
pub mod page_repository;
pub mod presence_repository;
pub mod reference_repository;
pub mod safe_repository;
pub mod search_service_client;
pub mod share_repository;
pub mod social_provider_client;
pub mod trash_repository;
pub mod user_repository;

pub use account_repository::{AccountRepository, IdentityOutcome};
pub use asset_repository::AssetRepository;
pub use catalog_repository::{CatalogRepository, CatalogTransaction};
pub use collector_repository::CollectorRepository;
pub use diary_repository::DiaryRepository;
pub use file_store::{FileStore, readSamplePhoto};
pub use erasure_repository::ErasureRepository;
pub use friendship_repository::FriendshipRepository;
pub use goods_repository::GoodsRepository;
pub use job_repository::JobRepository;
pub use ml_worker_client::{MlWorkerClient, PreviewOutcome};
pub use page_file_repository::PageFileRepository;
pub use page_repository::{PageRepository, makeEmptyPageBody};
pub use presence_repository::PresenceRepository;
pub use reference_repository::ReferenceRepository;
pub use safe_repository::SafeRepository;
pub use search_service_client::{SearchOutcome, SearchServiceClient};
pub use share_repository::ShareRepository;
pub use social_provider_client::SocialProviderClient;
pub use trash_repository::TrashRepository;
pub use user_repository::UserRepository;
