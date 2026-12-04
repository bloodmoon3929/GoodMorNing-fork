//! What a published page shows, read from the page document the same way
//! the Python `snapshot()` did: stickers then polaroids, removed items
//! skipped, placement numbers clamped, captions cut to 70 characters. The
//! pictures are checked against the database afterwards (the service).

use serde_json::{Map, Number, Value};

use crate::constant::{
    AssetKind, PageField, PageItemField, SAMPLE_PHOTO_SOURCES, SNAPSHOT_ROTATION_RULE, SNAPSHOT_SIZE_RULE,
    SNAPSHOT_X_RULE, SNAPSHOT_Y_RULE, SocialLimit,
};
use crate::model::SnapshotPlacement;

/// One page item that may become a snapshot row, with every picture
/// source it names. The service tries the asset first; only when there is
/// none does it try the attachment, then the sample.
#[derive(Clone, Debug, PartialEq)]
pub struct SnapshotCandidate {
    kind: AssetKind,
    assetId: Option<String>,
    attachmentId: Option<String>,
    sampleName: Option<String>,
    placement: SnapshotPlacement,
    caption: String,
    tape: Option<String>,
}

impl SnapshotCandidate {
    pub fn getKind(&self) -> AssetKind {
        self.kind
    }

    pub fn getAssetId(&self) -> Option<&str> {
        self.assetId.as_deref()
    }

    pub fn getAttachmentId(&self) -> Option<&str> {
        self.attachmentId.as_deref()
    }

    pub fn getSampleName(&self) -> Option<&str> {
        self.sampleName.as_deref()
    }

    pub fn getPlacement(&self) -> &SnapshotPlacement {
        &self.placement
    }

    pub fn getTape(&self) -> Option<&str> {
        self.tape.as_deref()
    }

    pub fn getCaption(&self) -> &str {
        &self.caption
    }
}

/// Stickers (`items`) first, then polaroids (`diaryLayout`).
pub fn readSnapshotCandidates(pageBody: &Value) -> Vec<SnapshotCandidate> {
    let sources = [(AssetKind::Sticker, PageField::Stickers), (AssetKind::Photo, PageField::Photos)];
    let mut candidates = Vec::new();
    for (kind, pageField) in sources {
        let items = pageBody.get(pageField.getText()).and_then(Value::as_array);
        candidates.extend(items.into_iter().flatten().filter_map(|item| readCandidate(kind, item)));
    }
    candidates
}

fn readCandidate(kind: AssetKind, item: &Value) -> Option<SnapshotCandidate> {
    let fields = item.as_object().filter(|fields| !isTruthy(fields.get(PageItemField::Removed.getText())))?;
    let reference = readReference(kind, fields);
    let assetText = firstTruthy(reference.get(PageField::AssetReference.getText()), fields.get(PageItemField::BackendAssetId.getText()));
    Some(SnapshotCandidate {
        kind,
        assetId: Some(assetText).filter(|text| isAssetIdentifier(text)),
        attachmentId: Some(describeValue(reference.get(PageField::AttachmentReference.getText()))).filter(|text| isAttachmentIdentifier(text)),
        sampleName: readSampleName(kind, fields),
        placement: readPlacement(fields),
        caption: readCaption(fields),
        tape: readTape(kind, fields),
    })
}

/// `file`, or for stickers `preview` when set; anything but an object is empty.
fn readReference(kind: AssetKind, fields: &Map<String, Value>) -> Map<String, Value> {
    let mut reference = fields.get(PageItemField::File.getText());
    let preview = fields.get(PageItemField::Preview.getText());
    if kind == AssetKind::Sticker && isTruthy(preview) {
        reference = preview;
    }
    reference.and_then(Value::as_object).cloned().unwrap_or_default()
}

fn readTape(kind: AssetKind, fields: &Map<String, Value>) -> Option<String> {
    let tape = fields.get("tape").and_then(Value::as_str)?;
    (kind == AssetKind::Photo && ["kraft", "mint", "rose", "sky-ticket", "none"].contains(&tape))
        .then(|| tape.to_owned())
}

fn readSampleName(kind: AssetKind, fields: &Map<String, Value>) -> Option<String> {
    let source = fields.get(PageItemField::Source.getText()).and_then(Value::as_str)?;
    let isSample = kind == AssetKind::Photo && SAMPLE_PHOTO_SOURCES.contains(&source);
    isSample.then(|| source.to_owned())
}

fn readPlacement(fields: &Map<String, Value>) -> SnapshotPlacement {
    SnapshotPlacement::new([
        clampNumber(fields.get(PageItemField::HorizontalPosition.getText()), SNAPSHOT_X_RULE),
        clampNumber(fields.get(PageItemField::VerticalPosition.getText()), SNAPSHOT_Y_RULE),
        clampNumber(fields.get(PageItemField::Size.getText()), SNAPSHOT_SIZE_RULE),
        clampNumber(fields.get(PageItemField::Rotation.getText()), SNAPSHOT_ROTATION_RULE),
    ])
}

/// A number kept as sent when inside the range, the nearest bound when
/// outside, and the default when it is not a number (booleans included).
pub fn clampNumber(value: Option<&Value>, (defaultValue, lowest, highest): (i64, i64, i64)) -> Number {
    let number = match value {
        Some(Value::Number(number)) => number,
        _ => return Number::from(defaultValue),
    };
    let numeric = number.as_f64().unwrap_or(defaultValue as f64);
    if numeric < lowest as f64 {
        return Number::from(lowest);
    }
    if numeric > highest as f64 {
        return Number::from(highest);
    }
    number.clone()
}

fn readCaption(fields: &Map<String, Value>) -> String {
    let caption = fields.get(PageItemField::Caption.getText()).and_then(Value::as_str).unwrap_or_default();
    caption.chars().take(SocialLimit::CaptionCharacters.getCount()).collect()
}

/// Python truthiness of a JSON value.
fn isTruthy(value: Option<&Value>) -> bool {
    match value {
        None | Some(Value::Null) => false,
        Some(Value::Bool(flag)) => *flag,
        Some(Value::Number(number)) => number.as_f64().is_some_and(|numeric| numeric != 0.0),
        Some(Value::String(text)) => !text.is_empty(),
        Some(Value::Array(items)) => !items.is_empty(),
        Some(Value::Object(fields)) => !fields.is_empty(),
    }
}

/// `str(first or second or '')`.
fn firstTruthy(first: Option<&Value>, second: Option<&Value>) -> String {
    if isTruthy(first) {
        return describeValue(first);
    }
    describeValue(second)
}

/// The text Python's `str()` gives for an id-like value ('' when falsy).
fn describeValue(value: Option<&Value>) -> String {
    if !isTruthy(value) {
        return String::new();
    }
    match value {
        Some(Value::String(text)) => text.clone(),
        Some(Value::Number(number)) => number.to_string(),
        _ => String::new(),
    }
}

/// `[A-Za-z0-9_-]{1,80}`
fn isAssetIdentifier(text: &str) -> bool {
    !text.is_empty()
        && text.len() <= SocialLimit::AssetIdentifierCharacters.getCount()
        && text.bytes().all(|byte| byte.is_ascii_alphanumeric() || byte == b'_' || byte == b'-')
}

/// `[0-9a-f]{64}`
fn isAttachmentIdentifier(text: &str) -> bool {
    text.len() == SocialLimit::AttachmentIdentifierCharacters.getCount()
        && text.bytes().all(|byte| matches!(byte, b'0'..=b'9' | b'a'..=b'f'))
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    const FILE_ID: &str = "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef";

    #[test]
    fn placementNumbersAreClampedLikePython() {
        assert_eq!(clampNumber(Some(&json!(250)), SNAPSHOT_X_RULE), Number::from(100));
        assert_eq!(clampNumber(Some(&json!(-3.5)), SNAPSHOT_Y_RULE), Number::from(0));
        assert_eq!(clampNumber(Some(&json!(5)), SNAPSHOT_SIZE_RULE), Number::from(10));
        assert_eq!(clampNumber(Some(&json!(-200)), SNAPSHOT_ROTATION_RULE), Number::from(-180));
        assert_eq!(clampNumber(Some(&json!(42.5)), SNAPSHOT_X_RULE), Number::from_f64(42.5).unwrap());
        assert_eq!(clampNumber(Some(&json!(true)), SNAPSHOT_SIZE_RULE), Number::from(25));
        assert_eq!(clampNumber(Some(&json!("7")), SNAPSHOT_Y_RULE), Number::from(20));
        assert_eq!(clampNumber(None, SNAPSHOT_ROTATION_RULE), Number::from(0));
    }

    #[test]
    fn candidatesKeepOrderAndSkipRemovedItems() {
        let page = json!({
            "items": [
                {"file": {"__gmAsset": "pochita"}, "x": 120, "caption": "가".repeat(80)},
                {"backendAssetId": "dimoo", "removed": true},
                "not an object",
                {"preview": {"__gmAsset": "rabbit"}, "file": {"__gmAsset": "ignored"}},
            ],
            "diaryLayout": [
                {"file": {"__gmFile": FILE_ID}, "source": "theater", "rotation": 30},
                {"source": "photozone", "size": 95},
                {"source": "elsewhere"},
            ],
        });
        let candidates = readSnapshotCandidates(&page);
        let assets: Vec<Option<&str>> = candidates.iter().map(SnapshotCandidate::getAssetId).collect();
        assert_eq!(assets, [Some("pochita"), Some("rabbit"), None, None, None]);
        assert_eq!(candidates[0].getCaption().chars().count(), 70);
        assert_eq!(candidates[0].getPlacement().getValues()[0], &Number::from(100));
        assert_eq!((candidates[2].getAttachmentId(), candidates[2].getSampleName()), (Some(FILE_ID), Some("theater")));
        assert_eq!(candidates[3].getPlacement().getValues()[2], &Number::from(90));
        assert_eq!((candidates[4].getSampleName(), candidates[4].getKind()), (None, AssetKind::Photo));
    }

    #[test]
    fn malformedReferencesAreIgnored() {
        let page = json!({"items": [
            {"file": {"__gmAsset": "../etc"}, "backendAssetId": "fallback"},
            {"file": "pochita", "backendAssetId": "fallback"},
            {"file": {"__gmFile": "ABC"}},
        ], "diaryLayout": []});
        let candidates = readSnapshotCandidates(&page);
        assert_eq!(candidates[0].getAssetId(), None);
        assert_eq!(candidates[1].getAssetId(), Some("fallback"));
        assert_eq!((candidates[2].getAssetId(), candidates[2].getAttachmentId()), (None, None));
    }
}
