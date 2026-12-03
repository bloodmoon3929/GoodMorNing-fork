//! What every request handler shares: the database pool, the settings and
//! one HTTP client for the local AI worker.

use std::sync::Arc;

use sqlx::PgPool;

use crate::config::AppConfig;

#[derive(Clone)]
pub struct AppState {
    databasePool: PgPool,
    appConfig: Arc<AppConfig>,
    workerClient: reqwest::Client,
}

impl AppState {
    pub fn new(databasePool: PgPool, appConfig: AppConfig) -> Self {
        Self { databasePool, appConfig: Arc::new(appConfig), workerClient: reqwest::Client::new() }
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
}
