//! `/api/notebook/files`: photos (normalised to PNG) and GLB models
//! attached to notebook pages, content-addressed per owner.

use axum::http::StatusCode;
use serde_json::{Value, json};
use uuid::Uuid;

use crate::constant::{AttachmentName, ContentType, ErrorMessage, PageField, ResponseField};
use crate::error::{ApiError, ApiResult};
use crate::model::{UploadForm, User};
use crate::repository::{FileStore, PageFileRepository};
use crate::service::file_rules::{calculateAttachmentId, isAttachmentIdentifier};
use crate::service::image_rules::{isGlb, isValidGlb};
use crate::service::upload_processing::convertToNormalizedPng;
use crate::state::AppState;

pub struct AttachmentService<'state> {
    appState: &'state AppState,
    ownerId: Uuid,
}

impl<'state> AttachmentService<'state> {
    pub fn new(appState: &'state AppState, caller: &User) -> Self {
        Self { appState, ownerId: caller.getUserId() }
    }

    /// `{__gmFile, name, type}` for the stored attachment.
    pub async fn uploadAttachment(&self, uploadForm: &UploadForm) -> ApiResult<Value> {
        let uploadBytes = uploadForm.getUploadedFile().ok_or(ApiError::rejectInput(ErrorMessage::PhotoRequired))?;
        let (storedBytes, attachmentName, contentType) = prepareAttachment(uploadBytes).await?;
        let fileId = calculateAttachmentId(self.ownerId, &storedBytes);
        self.files().writeNotebookFile(&fileId, &storedBytes).await?;
        self.pageFiles().insertPageFile(&fileId, self.ownerId, contentType.getText()).await?;
        Ok(json!({
            PageField::AttachmentReference.getText(): fileId,
            ResponseField::Name.getText(): attachmentName.getText(),
            ResponseField::FileType.getText(): contentType.getText(),
        }))
    }

    /// The caller's own attachment; anyone else's is 404.
    pub async fn readAttachment(&self, fileId: &str) -> ApiResult<(ContentType, Vec<u8>)> {
        let missing = ApiError::reportMissing(ErrorMessage::FileNotFound);
        if !isAttachmentIdentifier(fileId) {
            return Err(missing);
        }
        let storedType = self.pageFiles().findOwnedFileType(self.ownerId, fileId).await?;
        let contentType = storedType.as_deref().and_then(ContentType::parseStoredText).ok_or(missing)?;
        let fileBytes = self.files().readNotebookFile(fileId).await?;
        Ok((contentType, fileBytes.ok_or(ApiError::reportMissing(ErrorMessage::FileNotFound))?))
    }

    fn files(&self) -> FileStore<'state> {
        FileStore::new(self.appState.getAppConfig().getDataDirectory())
    }

    fn pageFiles(&self) -> PageFileRepository<'state> {
        PageFileRepository::new(self.appState.getDatabasePool())
    }
}

/// A GLB is kept as sent once its header checks out; anything else must be
/// a readable image and is stored as a normalised PNG.
async fn prepareAttachment(uploadBytes: &[u8]) -> ApiResult<(Vec<u8>, AttachmentName, ContentType)> {
    if isGlb(uploadBytes) {
        if !isValidGlb(uploadBytes) {
            return Err(ApiError::rejectInput(ErrorMessage::GlbInvalid));
        }
        return Ok((uploadBytes.to_vec(), AttachmentName::Model, ContentType::GlbModel));
    }
    let pngBytes = convertToNormalizedPng(uploadBytes.to_vec(), false, StatusCode::UNPROCESSABLE_ENTITY).await?;
    Ok((pngBytes, AttachmentName::Photo, ContentType::Png))
}
