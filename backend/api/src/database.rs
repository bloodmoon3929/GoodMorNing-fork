//! Connecting to PostgreSQL and applying `backend/db/migrations`.

use std::path::Path;

use sqlx::PgPool;
use sqlx::migrate::Migrator;
use sqlx::postgres::PgPoolOptions;

use crate::constant::ImportText;

const MAXIMUM_CONNECTIONS: u32 = 10;

pub async fn connectDatabase(databaseUrl: &str) -> Result<PgPool, sqlx::Error> {
    PgPoolOptions::new().max_connections(MAXIMUM_CONNECTIONS).connect(databaseUrl).await
}

/// Applies every migration not applied yet, in file-name order.
pub async fn applyMigrations(databasePool: &PgPool, migrationsDirectory: &Path) -> Result<(), String> {
    let migrator = Migrator::new(migrationsDirectory).await.map_err(|failure| failure.to_string())?;
    migrator.run(databasePool).await.map_err(|failure| failure.to_string())
}

/// Refuses to run on a database that misses a migration (the API role
/// cannot change the schema; `goodmorning-api migrate` runs as the owner).
pub async fn verifyMigrationsApplied(databasePool: &PgPool, migrationsDirectory: &Path) -> Result<(), String> {
    let migrator = Migrator::new(migrationsDirectory).await.map_err(|failure| failure.to_string())?;
    let appliedRows: Vec<(i64,)> = sqlx::query_as("SELECT version FROM _sqlx_migrations WHERE success")
        .fetch_all(databasePool).await
        .map_err(|_| ImportText::MigrationsPendingMessage.getText().to_owned())?;
    let appliedVersions: Vec<i64> = appliedRows.into_iter().map(|(version,)| version).collect();
    let everyApplied = migrator.iter().all(|migration| appliedVersions.contains(&migration.version));
    everyApplied.then_some(()).ok_or_else(|| ImportText::MigrationsPendingMessage.getText().to_owned())
}
