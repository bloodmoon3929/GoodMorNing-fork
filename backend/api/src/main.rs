//! `goodmorning-api serve` (default) or `goodmorning-api migrate`.

#![allow(non_snake_case)]

use goodmorning_api::buildRouter;
use goodmorning_api::config::AppConfig;
use goodmorning_api::database::{applyMigrations, connectDatabase};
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
    serveRequests(AppState::new(databasePool, appConfig)).await
}

async fn serveRequests(appState: AppState) -> Result<(), String> {
    let listenAddress = appState.getAppConfig().getListenAddress().to_owned();
    let listener = tokio::net::TcpListener::bind(&listenAddress).await.map_err(|failure| failure.to_string())?;
    println!("GoodMorning API listening on http://{listenAddress}");
    axum::serve(listener, buildRouter(appState)).await.map_err(|failure| failure.to_string())
}
