//! Fixed strings of the treasure box (보물함): asset kinds, file names,
//! content types, job states and the AI worker's addresses.

/// `stickers.kind`, also the `kind` the app reads.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AssetKind {
    Sticker,
    Photo,
}

impl AssetKind {
    pub const fn getText(self) -> &'static str {
        match self {
            AssetKind::Sticker => "sticker",
            AssetKind::Photo => "photo",
        }
    }
}

/// Files inside `data/assets/<id>/`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AssetFile {
    StickerModel,
    StickerImage,
    StickerNormals,
    StickerInfo,
    StickerPointCloud,
    StickerSplat,
    ProcessImage,
    AnimatedPhoto,
    SourceImage,
}

/// The files `/files/{id}/{file}` may serve, in the Python API's order.
pub const SERVED_ASSET_FILES: [AssetFile; 7] = [
    AssetFile::StickerModel,
    AssetFile::StickerImage,
    AssetFile::StickerNormals,
    AssetFile::StickerInfo,
    AssetFile::StickerPointCloud,
    AssetFile::StickerSplat,
    AssetFile::ProcessImage,
];

impl AssetFile {
    pub const fn getText(self) -> &'static str {
        match self {
            AssetFile::StickerModel => "sticker.glb",
            AssetFile::StickerImage => "sticker.png",
            AssetFile::StickerNormals => "normal.png",
            AssetFile::StickerInfo => "sticker.json",
            AssetFile::StickerPointCloud => "sticker.ply",
            AssetFile::StickerSplat => "sticker.splat",
            AssetFile::ProcessImage => "process.jpg",
            AssetFile::AnimatedPhoto => "photo.gif",
            AssetFile::SourceImage => "source.png",
        }
    }

    pub const fn getContentType(self) -> ContentType {
        match self {
            AssetFile::StickerModel => ContentType::GlbModel,
            AssetFile::StickerImage | AssetFile::StickerNormals | AssetFile::SourceImage => ContentType::Png,
            AssetFile::StickerInfo => ContentType::Json,
            AssetFile::StickerPointCloud | AssetFile::StickerSplat => ContentType::Binary,
            AssetFile::ProcessImage => ContentType::Jpeg,
            AssetFile::AnimatedPhoto => ContentType::Gif,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ContentType {
    Png,
    Gif,
    Jpeg,
    Json,
    GlbModel,
    Binary,
}

impl ContentType {
    pub const fn getText(self) -> &'static str {
        match self {
            ContentType::Png => "image/png",
            ContentType::Gif => "image/gif",
            ContentType::Jpeg => "image/jpeg",
            ContentType::Json => "application/json",
            ContentType::GlbModel => "model/gltf-binary",
            ContentType::Binary => "application/octet-stream",
        }
    }

    /// The stored `page_files.mime` value back as a content type.
    pub fn parseStoredText(storedText: &str) -> Option<Self> {
        [ContentType::Png, ContentType::GlbModel].into_iter().find(|contentType| contentType.getText() == storedText)
    }
}

/// Names the app shows for notebook attachments.
#[derive(Clone, Copy, Debug)]
pub enum AttachmentName {
    Photo,
    Model,
}

impl AttachmentName {
    pub const fn getText(self) -> &'static str {
        match self {
            AttachmentName::Photo => "photo.png",
            AttachmentName::Model => "sticker.glb",
        }
    }
}

/// Folders inside the data directory.
#[derive(Clone, Copy, Debug)]
pub enum StorageFolder {
    Assets,
    NotebookFiles,
}

impl StorageFolder {
    pub const fn getText(self) -> &'static str {
        match self {
            StorageFolder::Assets => "assets",
            StorageFolder::NotebookFiles => "notebook-files",
        }
    }
}

/// `ml_jobs.state`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum JobState {
    Queued,
    Running,
    Failed,
}

impl JobState {
    pub const fn getText(self) -> &'static str {
        match self {
            JobState::Queued => "queued",
            JobState::Running => "running",
            JobState::Failed => "failed",
        }
    }
}

/// `ml_jobs.kind`.
#[derive(Clone, Copy, Debug)]
pub enum JobKind {
    Sticker,
}

impl JobKind {
    pub const fn getText(self) -> &'static str {
        match self {
            JobKind::Sticker => "sticker",
        }
    }
}

/// Progress messages the API itself writes (the worker writes the rest).
#[derive(Clone, Copy, Debug)]
pub enum JobMessage {
    Waiting,
    InterruptedByRestart,
}

impl JobMessage {
    pub const fn getText(self) -> &'static str {
        match self {
            JobMessage::Waiting => "차례를 기다리고 있어요",
            JobMessage::InterruptedByRestart => "서버가 재시작되어 중단됐어요. 다시 시도해 주세요.",
        }
    }
}

/// `sticker_ownership.origin`.
#[derive(Clone, Copy, Debug)]
pub enum OwnershipOrigin {
    Created,
}

impl OwnershipOrigin {
    pub const fn getText(self) -> &'static str {
        match self {
            OwnershipOrigin::Created => "created",
        }
    }
}

/// How the worker treats the photo background.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BackgroundMode {
    Automatic,
    Keep,
}

impl BackgroundMode {
    pub const fn getText(self) -> &'static str {
        match self {
            BackgroundMode::Automatic => "auto",
            BackgroundMode::Keep => "keep",
        }
    }

    pub fn parseText(modeText: &str) -> Option<Self> {
        [BackgroundMode::Automatic, BackgroundMode::Keep].into_iter().find(|mode| mode.getText() == modeText)
    }
}

/// The three stickers everyone sees: id, title, image in the sample folder.
/// The ids predate the current characters and stay so placed stickers keep
/// working; the server renames the rows and replaces the image on start.
pub const SAMPLE_STICKERS: [(&str, &str, &str); 3] = [
    ("pochita", "김입덕", "ipduk.png"),
    ("2026_11_24_08_15", "김입덕의 친구", "ipduk-friend.png"),
    ("2026_11_24_08_16", "전타쿠", "jeontaku.png"),
];

/// JSON keys in `stickers.metadata` and `ml_jobs.input`.
#[derive(Clone, Copy, Debug)]
pub enum StoredField {
    Sample,
    AssetId,
    Name,
    Engine,
    Background,
    Box,
    Source,
    Goods,
}

impl StoredField {
    pub const fn getText(self) -> &'static str {
        match self {
            StoredField::Sample => "sample",
            StoredField::AssetId => "asset_id",
            StoredField::Name => "name",
            StoredField::Engine => "engine",
            StoredField::Background => "background",
            StoredField::Box => "box",
            StoredField::Source => "source",
            StoredField::Goods => "goods",
        }
    }
}

/// Goods fields sent with a sticker (form names, also kept in the job input).
#[derive(Clone, Copy, Debug)]
pub enum GoodsField {
    SearchId,
    CandidateId,
    ManualUrl,
    ManualTitle,
    Barcode,
}

impl GoodsField {
    pub const fn getText(self) -> &'static str {
        match self {
            GoodsField::SearchId => "goods_search_id",
            GoodsField::CandidateId => "goods_candidate_id",
            GoodsField::ManualUrl => "goods_manual_url",
            GoodsField::ManualTitle => "goods_manual_title",
            GoodsField::Barcode => "goods_barcode",
        }
    }
}

/// Multipart field names the app sends.
#[derive(Clone, Copy, Debug)]
pub enum FormField {
    Photo,
    Attachment,
}

impl FormField {
    pub const fn getText(self) -> &'static str {
        match self {
            FormField::Photo => "photo",
            FormField::Attachment => "attachment",
        }
    }
}

/// The AI worker's local HTTP paths and the database channel it listens on.
#[derive(Clone, Copy, Debug)]
pub enum WorkerAddress {
    HealthPath,
    PreviewPath,
    BoxHeader,
    JobChannel,
}

impl WorkerAddress {
    pub const fn getText(self) -> &'static str {
        match self {
            WorkerAddress::HealthPath => "/health",
            WorkerAddress::PreviewPath => "/preview",
            WorkerAddress::BoxHeader => "x-sticker-box",
            WorkerAddress::JobChannel => "ml_jobs",
        }
    }
}

/// Header values set on file responses.
#[derive(Clone, Copy, Debug)]
pub enum HeaderText {
    PrivateNoStore,
}

impl HeaderText {
    pub const fn getText(self) -> &'static str {
        match self {
            HeaderText::PrivateNoStore => "private, no-store",
        }
    }
}

/// First bytes that identify an upload.
pub const GIF_SIGNATURES: [&[u8]; 2] = [b"GIF87a", b"GIF89a"];
pub const GLB_SIGNATURE: &[u8] = b"glTF";

/// Query values read as `true`, as FastAPI/pydantic accepted them.
pub const TRUE_WORDS: [&str; 6] = ["1", "true", "yes", "on", "t", "y"];
