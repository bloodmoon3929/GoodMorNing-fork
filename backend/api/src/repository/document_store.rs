//! Small local files the API reads: the login settings
//! (`data/auth.local.json`), the search service key, the legal notices,
//! the seed product list, and the backups folder it keeps tidy.

use std::io::ErrorKind;
use std::path::Path;
use std::time::{Duration, SystemTime};

use serde_json::{Map, Value};

const BYTE_ORDER_MARK: char = '\u{feff}';

/// The text of a file, `None` when it does not exist.
pub async fn readOptionalText(filePath: &Path) -> std::io::Result<Option<String>> {
    match tokio::fs::read_to_string(filePath).await {
        Ok(fileText) => Ok(Some(fileText.trim_start_matches(BYTE_ORDER_MARK).to_owned())),
        Err(failure) if failure.kind() == ErrorKind::NotFound => Ok(None),
        Err(failure) => Err(failure),
    }
}

/// A JSON object file: empty when missing, `Err` when unreadable or not
/// an object.
pub async fn readJsonObject(filePath: &Path) -> Result<Map<String, Value>, String> {
    let fileText = readOptionalText(filePath).await.map_err(|failure| failure.to_string())?;
    let fileText = match fileText.filter(|text| !text.trim().is_empty()) {
        Some(fileText) => fileText,
        None => return Ok(Map::new()),
    };
    match serde_json::from_str::<Value>(&fileText) {
        Ok(Value::Object(fields)) => Ok(fields),
        _ => Err(filePath.display().to_string()),
    }
}

/// A JSON file read at start-up (blocking), `None` when unreadable.
pub fn readJsonDocument(filePath: &Path) -> Option<Value> {
    let fileText = std::fs::read_to_string(filePath).ok()?;
    serde_json::from_str(fileText.trim_start_matches(BYTE_ORDER_MARK)).ok()
}

/// Deletes plain files (never links or folders) in `folder` last changed
/// more than `maximumAge` ago. Returns how many were deleted.
pub async fn removeStaleFiles(folder: &Path, maximumAge: Duration) -> std::io::Result<usize> {
    let mut folderEntries = match tokio::fs::read_dir(folder).await {
        Ok(folderEntries) => folderEntries,
        Err(failure) if failure.kind() == ErrorKind::NotFound => return Ok(0),
        Err(failure) => return Err(failure),
    };
    let mut removedCount = 0;
    while let Some(folderEntry) = folderEntries.next_entry().await? {
        if isStaleFile(&folderEntry, maximumAge).await {
            tokio::fs::remove_file(folderEntry.path()).await?;
            removedCount += 1;
        }
    }
    Ok(removedCount)
}

async fn isStaleFile(folderEntry: &tokio::fs::DirEntry, maximumAge: Duration) -> bool {
    let entryMetadata = match tokio::fs::symlink_metadata(folderEntry.path()).await {
        Ok(entryMetadata) => entryMetadata,
        Err(_) => return false,
    };
    let changedAt = entryMetadata.modified().unwrap_or_else(|_| SystemTime::now());
    let age = SystemTime::now().duration_since(changedAt).unwrap_or_default();
    entryMetadata.file_type().is_file() && age > maximumAge
}
