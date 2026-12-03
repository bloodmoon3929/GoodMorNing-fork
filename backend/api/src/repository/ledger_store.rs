//! The privacy erasure ledger on disk (`data/privacy-erasure/*.json`). It
//! lives outside the database and its backups, so restoring an old backup
//! cannot bring a withdrawn member back. Same files as the Python API.

use std::io;
use std::path::{Path, PathBuf};

use tokio::io::AsyncWriteExt;

use crate::constant::LedgerText;
use crate::model::ErasureRecord;

pub struct LedgerStore {
    ledgerDirectory: PathBuf,
}

impl LedgerStore {
    pub fn new(ledgerDirectory: &Path) -> Self {
        Self { ledgerDirectory: ledgerDirectory.to_path_buf() }
    }

    /// Writes `<user id>.json` once (kept if already there), atomically.
    pub async fn writeRecord(&self, erasureRecord: &ErasureRecord) -> io::Result<()> {
        self.prepareDirectory().await?;
        let recordPath = self.locateRecord(erasureRecord);
        if tokio::fs::try_exists(&recordPath).await? {
            return Ok(());
        }
        let temporaryPath = recordPath.with_extension(LedgerText::TemporaryExtension.getText());
        let recordBytes = serde_json::to_vec(erasureRecord).map_err(io::Error::other)?;
        let mut temporaryFile = tokio::fs::File::create(&temporaryPath).await?;
        temporaryFile.write_all(&recordBytes).await?;
        temporaryFile.sync_all().await?;
        drop(temporaryFile);
        tokio::fs::rename(&temporaryPath, &recordPath).await
    }

    /// Every readable record with its file; unreadable files are skipped.
    pub async fn listRecords(&self) -> io::Result<Vec<(PathBuf, ErasureRecord)>> {
        if !tokio::fs::try_exists(&self.ledgerDirectory).await? {
            return Ok(Vec::new());
        }
        self.refuseLinkedDirectory().await?;
        let mut directoryEntries = tokio::fs::read_dir(&self.ledgerDirectory).await?;
        let mut ledgerRecords = Vec::new();
        while let Some(directoryEntry) = directoryEntries.next_entry().await? {
            if let Some(erasureRecord) = readRecord(&directoryEntry.path()).await {
                ledgerRecords.push((directoryEntry.path(), erasureRecord));
            }
        }
        Ok(ledgerRecords)
    }

    pub async fn removeRecord(&self, recordPath: &Path) -> io::Result<()> {
        tokio::fs::remove_file(recordPath).await
    }

    async fn prepareDirectory(&self) -> io::Result<()> {
        tokio::fs::create_dir_all(&self.ledgerDirectory).await?;
        self.refuseLinkedDirectory().await
    }

    async fn refuseLinkedDirectory(&self) -> io::Result<()> {
        let metadata = tokio::fs::symlink_metadata(&self.ledgerDirectory).await?;
        if metadata.file_type().is_symlink() {
            return Err(io::Error::new(io::ErrorKind::InvalidInput, LedgerText::Folder.getText()));
        }
        Ok(())
    }

    fn locateRecord(&self, erasureRecord: &ErasureRecord) -> PathBuf {
        let fileName = format!("{}.{}", erasureRecord.getUserId(), LedgerText::RecordExtension.getText());
        self.ledgerDirectory.join(fileName)
    }
}

async fn readRecord(recordPath: &Path) -> Option<ErasureRecord> {
    let isRecord = recordPath.extension().is_some_and(|extension| extension == LedgerText::RecordExtension.getText());
    if !isRecord {
        return None;
    }
    let recordBytes = tokio::fs::read(recordPath).await.ok()?;
    serde_json::from_slice(&recordBytes).ok()
}
