//! The privacy erasure ledger, as the Python API kept it: a withdrawal is
//! written to `data/privacy-erasure/<user id>.json` before anything is
//! erased, and every record is re-applied at start-up and by the
//! maintenance task (so a member deleted after the last backup stays
//! deleted when that backup is restored). Records expire after 31 days.

use std::path::Path;

use chrono::{DateTime, Utc};
use sha2::{Digest, Sha256};
use sqlx::PgConnection;
use uuid::Uuid;

use crate::constant::LedgerText;
use crate::error::ApiResult;
use crate::model::ErasureRecord;
use crate::repository::LedgerStore;
use crate::repository::erasure_repository::applyErasureRecord;
use crate::state::AppState;

/// Records a withdrawal before it starts.
pub async fn recordErasureLedger(appState: &AppState, userId: Uuid, legacyOwner: Option<&str>) -> ApiResult<()> {
    let ownerHash = legacyOwner.map(|owner| hex::encode(Sha256::digest(owner.as_bytes())));
    let erasureRecord = ErasureRecord::new(userId, ownerHash, Utc::now());
    locateLedger(appState).writeRecord(&erasureRecord).await?;
    Ok(())
}

/// Re-applies every record and forgets the expired ones. Returns how many
/// records were applied.
pub async fn reapplyErasureLedger(appState: &AppState) -> ApiResult<usize> {
    let ledgerStore = locateLedger(appState);
    let ledgerEntries = ledgerStore.listRecords().await?;
    let ledgerRecords: Vec<ErasureRecord> = ledgerEntries.iter().map(|(_, erasureRecord)| erasureRecord.clone()).collect();
    let mut connection = appState.getDatabasePool().acquire().await?;
    applyLedgerRecords(&mut connection, &ledgerRecords).await?;
    let now = Utc::now();
    for (recordPath, erasureRecord) in ledgerEntries.iter().filter(|(_, erasureRecord)| erasureRecord.isExpired(now)) {
        ledgerStore.removeRecord(recordPath).await?;
        eprintln!("an expired erasure record for {} was removed", erasureRecord.getUserId().simple());
    }
    Ok(ledgerRecords.len())
}

/// Every record in `ledgerDirectory` (the import reads the Python files).
pub async fn readLedgerRecords(ledgerDirectory: &Path) -> std::io::Result<Vec<ErasureRecord>> {
    let ledgerEntries = LedgerStore::new(ledgerDirectory).listRecords().await?;
    Ok(ledgerEntries.into_iter().map(|(_, erasureRecord)| erasureRecord).collect())
}

/// Applies records on one connection (also inside the import transaction).
pub async fn applyLedgerRecords(connection: &mut PgConnection, ledgerRecords: &[ErasureRecord]) -> Result<(), sqlx::Error> {
    for erasureRecord in ledgerRecords {
        let ownerHash = erasureRecord.getOwnerHash().and_then(|hashText| hex::decode(hashText).ok());
        let keptUntil: DateTime<Utc> = erasureRecord.getKeptUntil();
        applyErasureRecord(connection, erasureRecord.getUserId(), ownerHash, keptUntil).await?;
    }
    Ok(())
}

fn locateLedger(appState: &AppState) -> LedgerStore {
    LedgerStore::new(&appState.getAppConfig().getDataDirectory().join(LedgerText::Folder.getText()))
}

#[cfg(test)]
mod tests {
    use chrono::Duration;

    use super::*;

    #[test]
    fn recordsReadThePythonFormat() {
        let pythonRecord = r#"{"user_id": "0b0f8c8e-4f4c-4d3c-9b8a-2f6b5f3c1a11", "owner_hash": "ab", "at": 1800000000.25}"#;
        let erasureRecord: ErasureRecord = serde_json::from_str(pythonRecord).unwrap();
        assert_eq!(erasureRecord.getOwnerHash(), Some("ab"));
        assert_eq!(erasureRecord.getKeptUntil().timestamp(), 1_800_000_000 + 31 * 86_400);
        assert!(!erasureRecord.isExpired(erasureRecord.getKeptUntil() - Duration::seconds(1)));
        assert!(erasureRecord.isExpired(erasureRecord.getKeptUntil() + Duration::seconds(1)));
    }

    #[tokio::test]
    async fn recordIsWrittenOnceAndListed() {
        let ledgerDirectory = tempfile::tempdir().unwrap();
        let ledgerStore = LedgerStore::new(ledgerDirectory.path());
        let userId = Uuid::new_v4();
        let firstRecord = ErasureRecord::new(userId, Some("aa".into()), Utc::now());
        ledgerStore.writeRecord(&firstRecord).await.unwrap();
        ledgerStore.writeRecord(&ErasureRecord::new(userId, None, Utc::now())).await.unwrap();
        let ledgerRecords = readLedgerRecords(ledgerDirectory.path()).await.unwrap();
        assert_eq!(ledgerRecords, vec![firstRecord]);
        let stored = std::fs::read_to_string(ledgerDirectory.path().join(format!("{userId}.json"))).unwrap();
        assert!(stored.contains("\"user_id\"") && stored.contains("\"owner_hash\"") && stored.contains("\"at\""));
    }
}
