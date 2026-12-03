//! Service layer (ViewModel): rules and orchestration between controllers
//! and repositories.

pub mod auth_service;
pub mod notebook_service;
pub mod page_rules;
pub mod token_service;

pub use auth_service::{AuthService, describeCaller};
pub use notebook_service::NotebookService;
