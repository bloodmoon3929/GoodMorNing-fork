//! What every request handler shares: the database pool, the settings and
//! one HTTP client for the local AI worker, and the per-member request locks.

use std::sync::Arc;

use sqlx::PgPool;

use crate::config::AppConfig;
use crate::service::member_lock::MemberLocks;

#[derive(Clone)]
pub struct AppState {
    databasePool: PgPool,
    appConfig: Arc<AppConfig>,
    workerClient: reqwest::Client,
    memberLocks: MemberLocks,
}

impl AppState {
    pub fn new(databasePool: PgPool, appConfig: AppConfig) -> Self {
        Self { databasePool, appConfig: Arc::new(appConfig), workerClient: reqwest::Client::new(), memberLocks: MemberLocks::default() }
    }

    pub fn getDatabasePool(&self) -> &PgPool {
        &self.databasePool
    }

    pub fn getAppConfig(&self) -> &AppConfig {
        &self.appConfig
    }

    pub fn getWorkerClient(&self) -> &reqwest::Client {
        &self.workerClient
    }

    /// Serialises each member's requests (see `request_guard`).
    pub fn getMemberLocks(&self) -> &MemberLocks {
        &self.memberLocks
    }
}
