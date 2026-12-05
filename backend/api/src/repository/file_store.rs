//! Files under the data directory: `assets/<id>/…` for stickers and photos,
//! `notebook-files/<id>` for page attachments. Ids are checked by the
//! services before they reach here, so they never contain path separators.

use std::io::ErrorKind;
use std::path::{Path, PathBuf};

use crate::constant::{AssetFile, StorageFolder};

pub struct FileStore<'config> {
    dataDirectory: &'config Path,
}

impl<'config> FileStore<'config> {
    pub fn new(dataDirectory: &'config Path) -> Self {
        Self { dataDirectory }
    }

    pub fn locateAssetDirectory(&self, assetId: &str) -> PathBuf {
        self.dataDirectory.join(StorageFolder::Assets.getText()).join(assetId)
    }

    /// The path the worker reads, relative to the data directory.
    pub fn describeAssetFile(assetId: &str, assetFile: AssetFile) -> String {
        format!("{}/{assetId}/{}", StorageFolder::Assets.getText(), assetFile.getText())
    }

    /// The file's bytes, or `None` when it does not exist.
    pub async fn readAssetFile(&self, assetId: &str, assetFile: AssetFile) -> std::io::Result<Option<Vec<u8>>> {
        readOptionalFile(&self.locateAssetDirectory(assetId).join(assetFile.getText())).await
    }

    pub async fn hasAssetFile(&self, assetId: &str, assetFile: AssetFile) -> bool {
        tokio::fs::metadata(self.locateAssetDirectory(assetId).join(assetFile.getText())).await
            .is_ok_and(|fileMetadata| fileMetadata.is_file())
    }

    pub async fn writeAssetFile(&self, assetId: &str, assetFile: AssetFile, fileBytes: &[u8]) -> std::io::Result<()> {
        let assetDirectory = self.locateAssetDirectory(assetId);
        tokio::fs::create_dir_all(&assetDirectory).await?;
        tokio::fs::write(assetDirectory.join(assetFile.getText()), fileBytes).await
    }

    /// Puts the sample image in place. A different image already there (an
    /// earlier sample) is replaced together with any files made from it.
    pub async fn copySampleImage(&self, sourceImage: &Path, sampleId: &str) -> std::io::Result<()> {
        let imageBytes = tokio::fs::read(sourceImage).await?;
        let currentBytes = self.readAssetFile(sampleId, AssetFile::StickerImage).await?;
        if currentBytes.as_deref() == Some(imageBytes.as_slice()) {
            return Ok(());
        }
        self.removeAssetDirectory(sampleId).await?;
        self.writeAssetFile(sampleId, AssetFile::StickerImage, &imageBytes).await
    }

    pub async fn removeAssetDirectory(&self, assetId: &str) -> std::io::Result<()> {
        match tokio::fs::remove_dir_all(self.locateAssetDirectory(assetId)).await {
            Err(failure) if failure.kind() != ErrorKind::NotFound => Err(failure),
            _ => Ok(()),
        }
    }

    pub async fn writeNotebookFile(&self, fileId: &str, fileBytes: &[u8]) -> std::io::Result<()> {
        let folder = self.dataDirectory.join(StorageFolder::NotebookFiles.getText());
        tokio::fs::create_dir_all(&folder).await?;
        tokio::fs::write(folder.join(fileId), fileBytes).await
    }

    /// Removes a notebook file; a missing file is fine.
    pub async fn removeNotebookFile(&self, fileId: &str) -> std::io::Result<()> {
        let filePath = self.dataDirectory.join(StorageFolder::NotebookFiles.getText()).join(fileId);
        match tokio::fs::remove_file(filePath).await {
            Err(failure) if failure.kind() != ErrorKind::NotFound => Err(failure),
            _ => Ok(()),
        }
    }

    pub async fn readNotebookFile(&self, fileId: &str) -> std::io::Result<Option<Vec<u8>>> {
        readOptionalFile(&self.dataDirectory.join(StorageFolder::NotebookFiles.getText()).join(fileId)).await
    }
}

/// A sample polaroid shipped with the app (`<samples>/<name>.jpg`).
pub async fn readSamplePhoto(sampleImagesDirectory: &Path, sampleName: &str) -> std::io::Result<Option<Vec<u8>>> {
    let fileName = format!("{sampleName}{}", crate::constant::SAMPLE_PHOTO_EXTENSION);
    readOptionalFile(&sampleImagesDirectory.join(fileName)).await
}

async fn readOptionalFile(filePath: &Path) -> std::io::Result<Option<Vec<u8>>> {
    match tokio::fs::read(filePath).await {
        Ok(fileBytes) => Ok(Some(fileBytes)),
        Err(failure) if failure.kind() == ErrorKind::NotFound => Ok(None),
        Err(failure) => Err(failure),
    }
}
