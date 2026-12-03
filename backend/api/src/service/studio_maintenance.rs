//! Start-up and background upkeep of the treasure box: seeding the three
//! samples, failing jobs a stopped server left running, and emptying the
//! bin every midnight (Asia/Seoul).

use chrono::{DateTime, Utc};
use sqlx::PgPool;

use crate::constant::{SAMPLE_STICKERS, StorageFolder};
use crate::error::ApiResult;
use crate::repository::{AssetRepository, FileStore, JobRepository, TrashRepository};
use crate::service::trash_schedule::{calculateNextMidnight, calculateTrashCutoff};
use crate::state::AppState;

/// Copies the sample images into `data/assets` when missing and inserts the
/// sample rows once. A missing source image is reported, not fatal.
pub async fn seedSampleStickers(appState: &AppState) -> ApiResult<()> {
    let appConfig = appState.getAppConfig();
    let fileStore = FileStore::new(appConfig.getDataDirectory());
    let assetRepository = AssetRepository::new(appState.getDatabasePool());
    for (sampleId, sampleTitle, imageName) in SAMPLE_STICKERS {
        let sourceImage = appConfig.getSampleImagesDirectory().join(imageName);
        if let Err(copyFailure) = fileStore.copySampleImage(&sourceImage, sampleId).await {
            eprintln!("sample image {} not copied: {copyFailure}", sourceImage.display());
        }
        assetRepository.seedSampleSticker(sampleId, sampleTitle).await?;
    }
    Ok(())
}

/// Jobs still `running` belong to a worker run that ended with the server.
pub async fn recoverInterruptedJobs(databasePool: &PgPool) -> ApiResult<u64> {
    Ok(JobRepository::new(databasePool).failInterruptedJobs().await?)
}

/// Deletes bin entries due at `now` and the files of stickers nobody owns
/// any more. Returns the ids of the deleted stickers.
pub async fn purgeExpiredTrash(appState: &AppState, now: DateTime<Utc>) -> ApiResult<Vec<String>> {
    let orphanIds = TrashRepository::new(appState.getDatabasePool()).purgeTrashedBefore(calculateTrashCutoff(now)).await?;
    let fileStore = FileStore::new(appState.getAppConfig().getDataDirectory());
    for orphanId in &orphanIds {
        fileStore.removeAssetDirectory(orphanId).await?;
    }
    Ok(orphanIds)
}

/// Runs forever: purge now (catching up after downtime), then at every
/// following midnight in Korea.
pub async fn runTrashPurgeLoop(appState: AppState) {
    loop {
        if let Err(purgeFailure) = purgeExpiredTrash(&appState, Utc::now()).await {
            eprintln!("trash purge failed: {:?}", purgeFailure.getErrorMessage());
        }
        let waitDuration = (calculateNextMidnight(Utc::now()) - Utc::now()).to_std().unwrap_or_default();
        tokio::time::sleep(waitDuration).await;
    }
}

/// Makes sure the folders the API writes into exist.
pub async fn prepareStorageFolders(appState: &AppState) -> ApiResult<()> {
    let dataDirectory = appState.getAppConfig().getDataDirectory();
    for storageFolder in [StorageFolder::Assets, StorageFolder::NotebookFiles] {
        tokio::fs::create_dir_all(dataDirectory.join(storageFolder.getText())).await?;
    }
    Ok(())
}
