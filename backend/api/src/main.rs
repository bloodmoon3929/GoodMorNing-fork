//! `goodmorning-api serve` (default), `goodmorning-api migrate`,
//! `goodmorning-api grant-catalog-admin <member public id>`, or
//! `goodmorning-api import-legacy [--from <url>] [--apply] [--catalog-admins <file>]`.
//!
//! Only `migrate` changes the schema (run it with the owner's database
//! URL); every other command refuses a database with pending migrations.

#![allow(non_snake_case)]

use std::net::SocketAddr;

use goodmorning_api::buildRouter;
use goodmorning_api::config::AppConfig;
use goodmorning_api::constant::{CatalogText, ImportText};
use goodmorning_api::database::{applyMigrations, connectDatabase, verifyMigrationsApplied};
use goodmorning_api::model::ImportOptions;
use goodmorning_api::repository::CatalogRepository;
use goodmorning_api::service::account_erasure::runAccountMaintenanceLoop;
use goodmorning_api::service::erasure_ledger::reapplyErasureLedger;
use goodmorning_api::service::legacy_import::importLegacyDatabase;
use goodmorning_api::service::legacy_report::{describeDatabaseFailure, formatImportReport};
use goodmorning_api::service::radar_service::runPresenceCleanupLoop;
use goodmorning_api::service::studio_maintenance::{
    prepareStorageFolders, recoverInterruptedJobs, runTrashPurgeLoop, seedSampleStickers,
};
use goodmorning_api::state::AppState;
use sqlx::PgPool;

const MIGRATE_COMMAND: &str = "migrate";

#[tokio::main]
async fn main() -> Result<(), String> {
    let appConfig = AppConfig::loadFromEnvironment()?;
    let databasePool = connectDatabase(appConfig.getDatabaseUrl()).await.map_err(|failure| describeDatabaseFailure(&failure))?;
    let commandArguments: Vec<String> = std::env::args().skip(1).collect();
    runCommand(databasePool, appConfig, &commandArguments).await
}

async fn runCommand(databasePool: PgPool, appConfig: AppConfig, commandArguments: &[String]) -> Result<(), String> {
    let commandName = commandArguments.first().cloned().unwrap_or_default();
    if commandName == MIGRATE_COMMAND {
        return migrateDatabase(&databasePool, &appConfig).await;
    }
    verifyMigrationsApplied(&databasePool, appConfig.getMigrationsDirectory()).await?;
    if commandName == CatalogText::GrantCommand.getText() {
        return grantCatalogAdmin(&databasePool, commandArguments.get(1).cloned()).await;
    }
    if commandName == ImportText::Command.getText() {
        return importLegacy(&databasePool, &appConfig, &commandArguments[1..]).await;
    }
    serveRequests(AppState::new(databasePool, appConfig)).await
}

async fn migrateDatabase(databasePool: &PgPool, appConfig: &AppConfig) -> Result<(), String> {
    applyMigrations(databasePool, appConfig.getMigrationsDirectory()).await?;
    println!("migrations applied");
    Ok(())
}

/// Lets the member with this public id use the catalog management page.
async fn grantCatalogAdmin(databasePool: &PgPool, publicIdText: Option<String>) -> Result<(), String> {
    let publicId = publicIdText.as_deref().and_then(|text| uuid::Uuid::parse_str(text.trim()).ok())
        .ok_or_else(|| format!("usage: goodmorning-api {} <member public id>", CatalogText::GrantCommand.getText()))?;
    let granted = CatalogRepository::new(databasePool).grantCatalogAdmin(publicId).await.map_err(|failure| failure.to_string())?;
    if !granted {
        return Err(format!("no active member has public id {publicId}"));
    }
    println!("member {publicId} can manage the product catalog");
    Ok(())
}

/// Dry run by default; prints counts only and fails when they differ.
async fn importLegacy(databasePool: &PgPool, appConfig: &AppConfig, importArguments: &[String]) -> Result<(), String> {
    let environmentUrl = std::env::var(ImportText::LegacyUrlVariable.getText()).ok().filter(|url| !url.is_empty());
    let importOptions = ImportOptions::parseArguments(importArguments, appConfig.getDataDirectory(), environmentUrl)?;
    let legacyPool = connectDatabase(importOptions.getLegacyDatabaseUrl()).await.map_err(|failure| describeDatabaseFailure(&failure))?;
    let importReport = importLegacyDatabase(&legacyPool, databasePool, &importOptions).await?;
    println!("{}", formatImportReport(&importReport));
    if !importReport.isConsistent() {
        return Err(ImportText::MismatchMessage.getText().to_owned());
    }
    let outcomeMessage = match importReport.isCommitted() {
        true => ImportText::AppliedMessage,
        false => ImportText::DryRunMessage,
    };
    println!("{}", outcomeMessage.getText());
    Ok(())
}

/// Folders, the three samples, the erasure ledger, and jobs a previous run
/// left `running`.
async fn prepareStudio(appState: &AppState) -> Result<(), String> {
    let describeFailure = |failure: goodmorning_api::error::ApiError| format!("{:?}", failure.getErrorMessage());
    prepareStorageFolders(appState).await.map_err(describeFailure)?;
    seedSampleStickers(appState).await.map_err(describeFailure)?;
    let ledgerRecords = reapplyErasureLedger(appState).await.map_err(describeFailure)?;
    println!("re-applied {ledgerRecords} privacy erasure record(s)");
    let interruptedJobs = recoverInterruptedJobs(appState.getDatabasePool()).await.map_err(describeFailure)?;
    println!("marked {interruptedJobs} interrupted sticker job(s) as failed");
    Ok(())
}

/// Starts the background upkeep and serves HTTP (with peer addresses for
/// the login rate limit).
async fn serveRequests(appState: AppState) -> Result<(), String> {
    prepareStudio(&appState).await?;
    tokio::spawn(runTrashPurgeLoop(appState.clone()));
    tokio::spawn(runPresenceCleanupLoop(appState.clone()));
    tokio::spawn(runAccountMaintenanceLoop(appState.clone()));
    let listenAddress = appState.getAppConfig().getListenAddress().to_owned();
    let listener = tokio::net::TcpListener::bind(&listenAddress).await.map_err(|failure| failure.to_string())?;
    println!("GoodMorning API listening on http://{listenAddress}");
    let service = buildRouter(appState).into_make_service_with_connect_info::<SocketAddr>();
    axum::serve(listener, service).await.map_err(|failure| failure.to_string())
}
