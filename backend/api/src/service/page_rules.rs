//! Rules for page documents sent by the app. Pure functions: they only look
//! at JSON, so they are unit-tested without a database.

use axum::http::StatusCode;
use serde_json::{Map, Value, json};

use crate::constant::{
    ASSET_PARTS, COVER_DESIGN_FIELD, COVER_DESIGNS, DefaultText, ErrorMessage, Limit, PageField, SAFE_COLORS, SAFE_SIZES,
};
use crate::error::{ApiError, ApiResult};
use crate::model::Safe;

pub type PageDocument = Map<String, Value>;

/// A file or sticker a page points at; checked for ownership before saving.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PageReference {
    Attachment(String),
    Sticker(String),
}

/// Parses the raw request body: at most 512 KiB, a JSON object whose
/// `items` (≤60) and `diaryLayout` (≤100) are lists.
pub fn parsePageDocument(rawBody: &[u8]) -> ApiResult<PageDocument> {
    if rawBody.len() as i64 > Limit::PageBodyBytes.getValue() {
        return Err(ApiError::new(StatusCode::PAYLOAD_TOO_LARGE, ErrorMessage::PageTooLarge));
    }
    let parsed: Value = serde_json::from_slice(rawBody)
        .map_err(|_| ApiError::rejectInput(ErrorMessage::PageFormatInvalid))?;
    let pageDocument = match parsed {
        Value::Object(object) => object,
        _ => return Err(ApiError::rejectInput(ErrorMessage::PageFormatInvalid)),
    };
    checkListLimit(&pageDocument, PageField::Stickers, Limit::PageStickers, ErrorMessage::PageStickerLimit)?;
    checkListLimit(&pageDocument, PageField::Photos, Limit::PagePhotos, ErrorMessage::PagePhotoLayoutInvalid)?;
    Ok(pageDocument)
}

/// A cover only carries a title (≤24 characters, empty means the default).
pub fn readCoverTitle(pageDocument: &PageDocument) -> ApiResult<String> {
    let rejectCover = || ApiError::rejectInput(ErrorMessage::CoverTitleInvalid);
    let title = pageDocument.get(PageField::Title.getText()).and_then(Value::as_str).ok_or_else(rejectCover)?;
    let hasPlacements = !readList(pageDocument, PageField::Stickers).is_empty()
        || !readList(pageDocument, PageField::Photos).is_empty();
    if hasPlacements || hasLegacyPhoto(pageDocument) || countCharacters(title) > Limit::TitleCharacters.getCount() {
        return Err(rejectCover());
    }
    if title.trim().is_empty() {
        return Ok(DefaultText::DiaryTitle.getText().to_owned());
    }
    Ok(title.to_owned())
}

/// The cover design in the cover document: `None` when absent (keep the
/// current one), 422 when it is not one of the known designs.
pub fn readCoverDesign(pageDocument: &PageDocument) -> ApiResult<Option<String>> {
    let known = |design: &Value| design.as_str().filter(|design| COVER_DESIGNS.contains(design)).map(str::to_owned);
    pageDocument
        .get(COVER_DESIGN_FIELD)
        .map(|design| known(design).ok_or(ApiError::rejectInput(ErrorMessage::CoverDesignInvalid)))
        .transpose()
}

/// The safe: style (name ≤24, known colour and size) plus stickers and
/// polaroids, every placement an object; stickers are forced to `sticker`.
pub fn readSafe(pageDocument: &PageDocument) -> ApiResult<Safe> {
    let emptyStyle = Value::Object(Map::new());
    let style = pageDocument.get(PageField::SafeStyle.getText()).unwrap_or(&emptyStyle);
    let safeName = readStyleText(style, PageField::SafeName, "")?;
    let doorColor = readStyleText(style, PageField::SafeColor, DefaultText::SafeColor.getText())?;
    let doorSize = readStyleText(style, PageField::SafeSize, DefaultText::SafeSize.getText())?;
    let validStyle = countCharacters(&safeName) <= Limit::TitleCharacters.getCount()
        && SAFE_COLORS.contains(&doorColor.as_str()) && SAFE_SIZES.contains(&doorSize.as_str());
    if !validStyle {
        return Err(ApiError::rejectInput(ErrorMessage::SafeStyleInvalid));
    }
    let doorDecorations = buildDoorDecorations(pageDocument)?;
    Ok(Safe::new(safeName, doorColor, doorSize, doorDecorations))
}

/// The document the app reads back for its safe.
pub fn presentSafe(safe: &Safe) -> Value {
    let mut pageDocument = safe.getDoorDecorations().as_object().cloned().unwrap_or_default();
    let style = json!({
        PageField::SafeName.getText(): safe.getSafeName(),
        PageField::SafeColor.getText(): safe.getDoorColor(),
        PageField::SafeSize.getText(): safe.getDoorSize(),
    });
    pageDocument.insert(PageField::SafeStyle.getText().to_owned(), style);
    Value::Object(pageDocument)
}

/// Every `{"__gmFile": …}` and `{"__gmAsset": …, "part": …}` in the page.
pub fn collectReferences(pageDocument: &PageDocument) -> ApiResult<Vec<PageReference>> {
    let mut references = Vec::new();
    for value in pageDocument.values() {
        walkReferences(value, 1, &mut references)?;
    }
    Ok(references)
}

fn walkReferences(value: &Value, depth: i64, references: &mut Vec<PageReference>) -> ApiResult<()> {
    if depth > Limit::PageNestingDepth.getValue() {
        return Err(ApiError::rejectInput(ErrorMessage::PageTooDeep));
    }
    let children: Vec<&Value> = match value {
        Value::Object(object) => {
            recordReference(object, references)?;
            object.values().collect()
        }
        Value::Array(items) => items.iter().collect(),
        _ => Vec::new(),
    };
    children.into_iter().try_for_each(|child| walkReferences(child, depth + 1, references))
}

fn recordReference(object: &PageDocument, references: &mut Vec<PageReference>) -> ApiResult<()> {
    if let Some(attachment) = object.get(PageField::AttachmentReference.getText()) {
        references.push(PageReference::Attachment(stringify(attachment)));
    }
    let sticker = match object.get(PageField::AssetReference.getText()) {
        Some(sticker) => sticker,
        None => return Ok(()),
    };
    let part = object.get(PageField::AssetPart.getText()).and_then(Value::as_str).unwrap_or_default();
    if !ASSET_PARTS.contains(&part) {
        return Err(ApiError::rejectInput(ErrorMessage::AssetPartInvalid));
    }
    references.push(PageReference::Sticker(stringify(sticker)));
    Ok(())
}

fn buildDoorDecorations(pageDocument: &PageDocument) -> ApiResult<Value> {
    let stickers = readList(pageDocument, PageField::Stickers);
    let photos = readList(pageDocument, PageField::Photos);
    let allObjects = stickers.iter().chain(photos.iter()).all(Value::is_object);
    if !allObjects || hasLegacyPhoto(pageDocument) {
        return Err(ApiError::rejectInput(ErrorMessage::SafePlacementInvalid));
    }
    let finishedStickers: Vec<Value> = stickers.iter().cloned().map(markStickerFinish).collect();
    Ok(json!({ PageField::Stickers.getText(): finishedStickers, PageField::Photos.getText(): photos }))
}

fn markStickerFinish(mut placement: Value) -> Value {
    if let Value::Object(fields) = &mut placement {
        let finish = Value::from(DefaultText::StickerFinish.getText());
        fields.insert(PageField::Finish.getText().to_owned(), finish);
    }
    placement
}

fn readStyleText(style: &Value, field: PageField, fallback: &str) -> ApiResult<String> {
    match style.get(field.getText()) {
        None | Some(Value::Null) => Ok(fallback.to_owned()),
        Some(Value::String(text)) => Ok(text.clone()),
        Some(_) => Err(ApiError::rejectInput(ErrorMessage::SafeStyleInvalid)),
    }
}

fn checkListLimit(pageDocument: &PageDocument, field: PageField, limit: Limit, errorMessage: ErrorMessage) -> ApiResult<()> {
    match pageDocument.get(field.getText()) {
        Some(Value::Array(entries)) if entries.len() <= limit.getCount() => Ok(()),
        _ => Err(ApiError::rejectInput(errorMessage)),
    }
}

fn readList(pageDocument: &PageDocument, field: PageField) -> Vec<Value> {
    pageDocument.get(field.getText()).and_then(Value::as_array).cloned().unwrap_or_default()
}

fn hasLegacyPhoto(pageDocument: &PageDocument) -> bool {
    pageDocument.get(PageField::LegacyPhoto.getText()).is_some_and(|photo| !photo.is_null())
}

fn stringify(value: &Value) -> String {
    value.as_str().map(str::to_owned).unwrap_or_else(|| value.to_string())
}

fn countCharacters(text: &str) -> usize {
    text.chars().count()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(text: &str) -> ApiResult<PageDocument> {
        parsePageDocument(text.as_bytes())
    }

    #[test]
    fn pageListsAreLimited() {
        assert!(parse(r#"{"items": [], "diaryLayout": []}"#).is_ok());
        let tooMany = format!(r#"{{"items": [{}], "diaryLayout": []}}"#, vec!["{}"; 61].join(","));
        assert_eq!(parse(&tooMany).unwrap_err().getErrorMessage(), ErrorMessage::PageStickerLimit);
        assert_eq!(parse(r#"{"items": []}"#).unwrap_err().getErrorMessage(), ErrorMessage::PagePhotoLayoutInvalid);
        assert_eq!(parse("[]").unwrap_err().getErrorMessage(), ErrorMessage::PageFormatInvalid);
    }

    #[test]
    fn oversizedPageIsRejected() {
        let padding = "x".repeat(Limit::PageBodyBytes.getCount());
        let body = format!(r#"{{"items": [], "diaryLayout": [], "note": "{padding}"}}"#);
        assert_eq!(parse(&body).unwrap_err().getStatusCode(), StatusCode::PAYLOAD_TOO_LARGE);
    }

    #[test]
    fn coverTitleRules() {
        let cover = parse(r#"{"title": "여름 굿즈", "items": [], "diaryLayout": [], "photo": null}"#).unwrap();
        assert_eq!(readCoverTitle(&cover).unwrap(), "여름 굿즈");
        let blank = parse(r#"{"title": "", "items": [], "diaryLayout": []}"#).unwrap();
        assert_eq!(readCoverTitle(&blank).unwrap(), DefaultText::DiaryTitle.getText());
        let long = parse(&format!(r#"{{"title": "{}", "items": [], "diaryLayout": []}}"#, "가".repeat(25))).unwrap();
        assert!(readCoverTitle(&long).is_err());
    }

    #[test]
    fn safeKeepsPolaroidsAndForcesStickerFinish() {
        let body = r#"{"items": [{"id": "s", "finish": "magnet"}], "diaryLayout": [{"id": "p"}],
                       "cabinetStyle": {"name": "내 금고", "color": "rose", "size": "wide"}}"#;
        let safe = readSafe(&parse(body).unwrap()).unwrap();
        assert_eq!((safe.getDoorColor(), safe.getDoorSize()), ("rose", "wide"));
        let presented = presentSafe(&safe);
        assert_eq!(presented["items"][0]["finish"], "sticker");
        assert_eq!(presented["diaryLayout"][0]["id"], "p");
        assert_eq!(presented["cabinetStyle"]["name"], "내 금고");
    }

    #[test]
    fn safeRejectsUnknownStyleAndLegacyPhoto() {
        let badColor = r#"{"items": [], "diaryLayout": [], "cabinetStyle": {"color": "gold"}}"#;
        assert_eq!(readSafe(&parse(badColor).unwrap()).unwrap_err().getErrorMessage(), ErrorMessage::SafeStyleInvalid);
        let legacy = r#"{"items": [], "diaryLayout": [], "photo": {"x": 1}}"#;
        assert_eq!(readSafe(&parse(legacy).unwrap()).unwrap_err().getErrorMessage(), ErrorMessage::SafePlacementInvalid);
    }

    #[test]
    fn referencesAreCollectedAndChecked() {
        let body = r#"{"items": [{"file": {"__gmAsset": "abc", "part": "model"}}],
                       "diaryLayout": [{"file": {"__gmFile": "f1"}}]}"#;
        let references = collectReferences(&parse(body).unwrap()).unwrap();
        assert!(references.contains(&PageReference::Sticker("abc".into())));
        assert!(references.contains(&PageReference::Attachment("f1".into())));
        let badPart = r#"{"items": [{"__gmAsset": "abc", "part": "source"}], "diaryLayout": []}"#;
        assert!(collectReferences(&parse(badPart).unwrap()).is_err());
    }
}
