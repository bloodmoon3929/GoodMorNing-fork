//! Erasing a withdrawn member, and the minute-by-minute account upkeep:
//! expired login records, signup tickets and provider tokens, management
//! backups older than 7 days, the privacy erasure ledger, and erasures that
//! could not finish at once.

use std::time::Duration;

use uuid::Uuid;

use crate::constant::{AccountLimit, AccountText, SECONDS_PER_DAY};
use crate::error::ApiResult;
use crate::repository::document_store::removeStaleFiles;
use crate::repository::{AccountRepository, ErasureRepository, FileStore};
use crate::service::erasure_ledger::reapplyErasureLedger;
use crate::service::file_rules::{isAssetIdentifier, isAttachmentIdentifier};
use crate::state::AppState;

/// Deletes the files only this member had (sticker folders, job folders,
/// notebook files) and then the member row; foreign keys remove the rest
/// (diaries, sessions, identities, goods, searches, friends, messages…).
pub async fn eraseMember(appState: &AppState, userId: Uuid) -> ApiResult<()> {
    let erasureRepository = ErasureRepository::new(appState.getDatabasePool());
    let fileStore = FileStore::new(appState.getAppConfig().getDataDirectory());
    let soleStickers = erasureRepository.listSoleStickers(userId).await?;
    let jobAssets = erasureRepository.listUnfinishedJobAssets(userId).await?;
    for assetId in soleStickers.iter().chain(jobAssets.iter()).filter(|assetId| isAssetIdentifier(assetId)) {
        fileStore.removeAssetDirectory(assetId).await?;
    }
    for fileId in erasureRepository.listNotebookFiles(userId).await?.iter().filter(|fileId| isAttachmentIdentifier(fileId)) {
        fileStore.removeNotebookFile(fileId).await?;
    }
    erasureRepository.deleteMemberRows(userId, &soleStickers).await?;
    Ok(())
}

/// One round of upkeep; a failing erasure is retried next round.
pub async fn maintainAccounts(appState: &AppState) -> ApiResult<()> {
    let accountRepository = AccountRepository::new(appState.getDatabasePool());
    accountRepository.purgeExpiredRecords().await?;
    appState.getSignupTickets().forgetExpired();
    appState.getProviderTokens().forgetExpired();
    let backupsFolder = appState.getAppConfig().getDataDirectory().join(AccountText::BackupsFolder.getText());
    let backupAge = Duration::from_secs((AccountLimit::BackupDays.getValue() * SECONDS_PER_DAY) as u64);
    removeStaleFiles(&backupsFolder, backupAge).await?;
    reapplyErasureLedger(appState).await?;
    for userId in accountRepository.listDeletingMembers().await? {
        if eraseMember(appState, userId).await.is_err() {
            eprintln!("a member erasure is still pending");
        }
    }
    Ok(())
}

/// Runs forever, once a minute.
pub async fn runAccountMaintenanceLoop(appState: AppState) {
    let mut ticker = tokio::time::interval(Duration::from_secs(AccountLimit::MaintenanceSeconds.getValue() as u64));
    loop {
        ticker.tick().await;
        if let Err(failure) = maintainAccounts(&appState).await {
            eprintln!("account maintenance failed: {:?}", failure.getErrorMessage());
        }
    }
}
