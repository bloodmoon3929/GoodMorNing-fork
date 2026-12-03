//! Service layer (ViewModel): rules and orchestration between controllers
//! and repositories.

pub mod asset_presenter;
pub mod asset_service;
pub mod attachment_service;
pub mod auth_service;
pub mod file_rules;
pub mod health_service;
pub mod image_rules;
pub mod notebook_service;
pub mod page_rules;
pub mod photo_service;
pub mod sticker_job_service;
pub mod studio_maintenance;
pub mod token_service;
pub mod trash_schedule;
pub mod upload_processing;

pub use asset_service::AssetService;
pub use attachment_service::AttachmentService;
pub use auth_service::{AuthService, describeCaller};
pub use notebook_service::NotebookService;
pub use photo_service::PhotoService;
pub use sticker_job_service::StickerJobService;
