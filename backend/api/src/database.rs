//! Connecting to PostgreSQL and applying `backend/db/migrations`.

use std::path::Path;

use sqlx::PgPool;
use sqlx::migrate::Migrator;
use sqlx::postgres::PgPoolOptions;

const MAXIMUM_CONNECTIONS: u32 = 10;

pub async fn connectDatabase(databaseUrl: &str) -> Result<PgPool, sqlx::Error> {
    PgPoolOptions::new().max_connections(MAXIMUM_CONNECTIONS).connect(databaseUrl).await
}

/// Applies every migration not applied yet, in file-name order.
pub async fn applyMigrations(databasePool: &PgPool, migrationsDirectory: &Path) -> Result<(), String> {
    let migrator = Migrator::new(migrationsDirectory).await.map_err(|failure| failure.to_string())?;
    migrator.run(databasePool).await.map_err(|failure| failure.to_string())
}
