//! `goodmorning-api serve` (default) or `goodmorning-api migrate`.

#![allow(non_snake_case)]

use goodmorning_api::buildRouter;
use goodmorning_api::config::AppConfig;
use goodmorning_api::database::{applyMigrations, connectDatabase};
use goodmorning_api::service::radar_service::runPresenceCleanupLoop;
use goodmorning_api::service::studio_maintenance::{
    prepareStorageFolders, recoverInterruptedJobs, runTrashPurgeLoop, seedSampleStickers,
};
use goodmorning_api::state::AppState;

const MIGRATE_COMMAND: &str = "migrate";

#[tokio::main]
async fn main() -> Result<(), String> {
    let appConfig = AppConfig::loadFromEnvironment()?;
    let databasePool = connectDatabase(appConfig.getDatabaseUrl()).await.map_err(|failure| failure.to_string())?;
    applyMigrations(&databasePool, appConfig.getMigrationsDirectory()).await?;
    if std::env::args().nth(1).as_deref() == Some(MIGRATE_COMMAND) {
        println!("migrations applied");
        return Ok(());
    }
    let appState = AppState::new(databasePool, appConfig);
    prepareStudio(&appState).await?;
    tokio::spawn(runTrashPurgeLoop(appState.clone()));
    tokio::spawn(runPresenceCleanupLoop(appState.clone()));
    serveRequests(appState).await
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

async fn serveRequests(appState: AppState) -> Result<(), String> {
    let listenAddress = appState.getAppConfig().getListenAddress().to_owned();
    let listener = tokio::net::TcpListener::bind(&listenAddress).await.map_err(|failure| failure.to_string())?;
    println!("GoodMorning API listening on http://{listenAddress}");
    axum::serve(listener, buildRouter(appState)).await.map_err(|failure| failure.to_string())
}
