//! `goodmorning-api serve` (default), `goodmorning-api migrate`, or
//! `goodmorning-api grant-catalog-admin <member public id>`.

#![allow(non_snake_case)]

use std::net::SocketAddr;

use goodmorning_api::buildRouter;
use goodmorning_api::config::AppConfig;
use goodmorning_api::constant::CatalogText;
use goodmorning_api::database::{applyMigrations, connectDatabase};
use goodmorning_api::repository::CatalogRepository;
use goodmorning_api::service::account_erasure::runAccountMaintenanceLoop;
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
    let databasePool = connectDatabase(appConfig.getDatabaseUrl()).await.map_err(|failure| failure.to_string())?;
    applyMigrations(&databasePool, appConfig.getMigrationsDirectory()).await?;
    let commandName = std::env::args().nth(1).unwrap_or_default();
    if commandName == MIGRATE_COMMAND {
        println!("migrations applied");
        return Ok(());
    }
    if commandName == CatalogText::GrantCommand.getText() {
        return grantCatalogAdmin(&databasePool, std::env::args().nth(2)).await;
    }
    let appState = AppState::new(databasePool, appConfig);
    prepareStudio(&appState).await?;
    serveRequests(appState).await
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

/// Folders, the three samples, and jobs a previous run left `running`.
async fn prepareStudio(appState: &AppState) -> Result<(), String> {
    let describeFailure = |failure: goodmorning_api::error::ApiError| format!("{:?}", failure.getErrorMessage());
    prepareStorageFolders(appState).await.map_err(describeFailure)?;
    seedSampleStickers(appState).await.map_err(describeFailure)?;
    let interruptedJobs = recoverInterruptedJobs(appState.getDatabasePool()).await.map_err(describeFailure)?;
    println!("marked {interruptedJobs} interrupted sticker job(s) as failed");
    Ok(())
}

/// Starts the background upkeep and serves HTTP (with peer addresses for
/// the login rate limit).
async fn serveRequests(appState: AppState) -> Result<(), String> {
    tokio::spawn(runTrashPurgeLoop(appState.clone()));
    tokio::spawn(runPresenceCleanupLoop(appState.clone()));
    tokio::spawn(runAccountMaintenanceLoop(appState.clone()));
    let listenAddress = appState.getAppConfig().getListenAddress().to_owned();
    let listener = tokio::net::TcpListener::bind(&listenAddress).await.map_err(|failure| failure.to_string())?;
    println!("GoodMorning API listening on http://{listenAddress}");
    let service = buildRouter(appState).into_make_service_with_connect_info::<SocketAddr>();
    axum::serve(listener, service).await.map_err(|failure| failure.to_string())
}
