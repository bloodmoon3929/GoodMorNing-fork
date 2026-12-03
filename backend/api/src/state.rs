//! What every request handler shares: the database pool and the settings.

use std::sync::Arc;

use sqlx::PgPool;

use crate::config::AppConfig;

#[derive(Clone)]
pub struct AppState {
    databasePool: PgPool,
    appConfig: Arc<AppConfig>,
}

impl AppState {
    pub fn new(databasePool: PgPool, appConfig: AppConfig) -> Self {
        Self { databasePool, appConfig: Arc::new(appConfig) }
    }

    pub fn getDatabasePool(&self) -> &PgPool {
        &self.databasePool
    }

    pub fn getAppConfig(&self) -> &AppConfig {
        &self.appConfig
    }
}
