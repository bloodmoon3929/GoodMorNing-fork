//! The frozen public copy of one diary page (`diary_shares.snapshot`).

use serde::{Deserialize, Serialize};
use serde_json::Number;

/// Where a snapshot row's picture comes from: `{"asset": id}`,
/// `{"file": id}` or `{"sample": name}`, as the Python API stored it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum SnapshotMedia {
    Asset(String),
    File(String),
    Sample(String),
}

/// Position, size and rotation of a row, already clamped.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SnapshotPlacement {
    x: Number,
    y: Number,
    size: Number,
    rotation: Number,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SnapshotRow {
    kind: String,
    media: SnapshotMedia,
    #[serde(flatten)]
    placement: SnapshotPlacement,
    caption: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    tape: Option<String>,
    #[serde(rename = "goods_title")]
    goodsTitle: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct DiarySnapshot {
    page: String,
    title: String,
    rows: Vec<SnapshotRow>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pages: Vec<SnapshotPage>,
}

/// The bounds of one page within the flat, revision-scoped image slots.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SnapshotPage {
    page: String,
    start: usize,
    end: usize,
    #[serde(rename = "paper_style")]
    paperStyle: serde_json::Value,
}

impl SnapshotPage {
    pub fn getPage(&self) -> &str {
        &self.page
    }

    pub fn getBounds(&self) -> (usize, usize) {
        (self.start, self.end)
    }

    pub fn getPaperStyle(&self) -> &serde_json::Value {
        &self.paperStyle
    }
}

impl SnapshotPlacement {
    pub fn new([x, y, size, rotation]: [Number; 4]) -> Self {
        Self { x, y, size, rotation }
    }

    pub fn getValues(&self) -> [&Number; 4] {
        [&self.x, &self.y, &self.size, &self.rotation]
    }
}

impl SnapshotRow {
    pub fn new(kind: String, media: SnapshotMedia, placement: SnapshotPlacement, caption: String) -> Self {
        Self { kind, media, placement, caption, tape: None, goodsTitle: None }
    }

    pub fn getKind(&self) -> &str {
        &self.kind
    }

    pub fn getMedia(&self) -> &SnapshotMedia {
        &self.media
    }

    pub fn getPlacement(&self) -> &SnapshotPlacement {
        &self.placement
    }

    pub fn getCaption(&self) -> &str {
        &self.caption
    }

    pub fn getTape(&self) -> Option<&str> {
        self.tape.as_deref()
    }

    pub fn attachTape(&mut self, tape: Option<&str>) {
        self.tape = tape.map(str::to_owned);
    }

    pub fn getGoodsTitle(&self) -> Option<&str> {
        self.goodsTitle.as_deref()
    }

    pub fn attachGoodsTitle(&mut self, goodsTitle: Option<String>) {
        self.goodsTitle = goodsTitle;
    }
}

impl DiarySnapshot {
    pub fn new(page: String, title: String, rows: Vec<SnapshotRow>) -> Self {
        Self { page, title, rows, pages: Vec::new() }
    }

    pub fn addPage(&mut self, page: String, paperStyle: serde_json::Value, rows: Vec<SnapshotRow>) {
        let start = self.rows.len();
        self.rows.extend(rows);
        self.pages.push(SnapshotPage { page, start, end: self.rows.len(), paperStyle });
    }

    pub fn getPages(&self) -> &[SnapshotPage] {
        &self.pages
    }

    pub fn getPage(&self) -> &str {
        &self.page
    }

    pub fn getTitle(&self) -> &str {
        &self.title
    }

    pub fn getRows(&self) -> &[SnapshotRow] {
        &self.rows
    }
}
