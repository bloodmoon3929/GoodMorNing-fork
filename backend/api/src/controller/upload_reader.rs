//! Reads a multipart upload within limits: the expected file up to 16 MiB
//! (413 with the endpoint's message beyond that), small text fields, and a
//! bounded number of fields. Malformed forms get a JSON 422, never plain text.

use axum::extract::Multipart;
use axum::extract::multipart::{Field, MultipartRejection};
use axum::http::StatusCode;

use crate::constant::{ErrorMessage, FormField, Limit};
use crate::error::{ApiError, ApiResult};
use crate::model::UploadForm;

pub async fn readUploadForm(multipart: Result<Multipart, MultipartRejection>, fileField: FormField, tooLargeMessage: ErrorMessage) -> ApiResult<UploadForm> {
    let mut multipart = multipart.map_err(|_| rejectForm())?;
    let mut uploadForm = UploadForm::new();
    let mut fieldCount = 0;
    while let Some(field) = multipart.next_field().await.map_err(|_| rejectForm())? {
        fieldCount += 1;
        if fieldCount > Limit::FormFields.getCount() {
            return Err(rejectForm());
        }
        recordField(&mut uploadForm, field, fileField, tooLargeMessage).await?;
    }
    Ok(uploadForm)
}

async fn recordField(uploadForm: &mut UploadForm, field: Field<'_>, fileField: FormField, tooLargeMessage: ErrorMessage) -> ApiResult<()> {
    let fieldName = field.name().unwrap_or_default().to_owned();
    if fieldName == fileField.getText() {
        let tooLarge = (StatusCode::PAYLOAD_TOO_LARGE, tooLargeMessage);
        uploadForm.attachUploadedFile(readLimitedField(field, Limit::UploadBytes, tooLarge).await?);
        return Ok(());
    }
    let tooLong = (StatusCode::UNPROCESSABLE_ENTITY, ErrorMessage::FormInvalid);
    let textBytes = readLimitedField(field, Limit::FormTextBytes, tooLong).await?;
    uploadForm.recordTextField(fieldName, String::from_utf8(textBytes).map_err(|_| rejectForm())?);
    Ok(())
}

/// Stops reading as soon as the field passes `byteLimit`.
async fn readLimitedField(mut field: Field<'_>, byteLimit: Limit, (overStatus, overMessage): (StatusCode, ErrorMessage)) -> ApiResult<Vec<u8>> {
    let mut fieldBytes = Vec::new();
    while let Some(chunk) = field.chunk().await.map_err(|_| rejectForm())? {
        if fieldBytes.len() + chunk.len() > byteLimit.getCount() {
            return Err(ApiError::new(overStatus, overMessage));
        }
        fieldBytes.extend_from_slice(&chunk);
    }
    Ok(fieldBytes)
}

fn rejectForm() -> ApiError {
    ApiError::rejectInput(ErrorMessage::FormInvalid)
}
