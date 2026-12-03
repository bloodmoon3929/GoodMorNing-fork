//! Fixed strings and limits of the collectors area (교류): published diary
//! snapshots, guestbook, visits, friends and messages.

/// `friendships.status`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FriendshipStatus {
    Pending,
    Accepted,
    Closed,
}

impl FriendshipStatus {
    pub const fn getText(self) -> &'static str {
        match self {
            FriendshipStatus::Pending => "pending",
            FriendshipStatus::Accepted => "accepted",
            FriendshipStatus::Closed => "closed",
        }
    }
}

/// The relation the app shows for another collector (`state`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RelationState {
    Available,
    Sent,
    Received,
    Accepted,
    Closed,
}

impl RelationState {
    pub const fn getText(self) -> &'static str {
        match self {
            RelationState::Available => "available",
            RelationState::Sent => "sent",
            RelationState::Received => "received",
            RelationState::Accepted => "accepted",
            RelationState::Closed => "closed",
        }
    }
}

/// Keys of the collectors and radar JSON responses.
#[derive(Clone, Copy, Debug)]
pub enum SocialField {
    Page,
    SelfView,
    Friendship,
    Revision,
    Rows,
    Slot,
    ImagePath,
    Entries,
    OwnNote,
    Note,
    Own,
    DiaryTitle,
    VisitedAt,
    Available,
    Thread,
    Published,
    HasMore,
    Messages,
    Text,
    GoodsTitle,
    SentAt,
    Sent,
    Lease,
    DurationSeconds,
    TtlSeconds,
    Nearby,
    Notify,
    RemainingSeconds,
    Clusters,
    Count,
    Band,
    Direction,
    Stopped,
}

/// Keys in the same order as the variants above.
const SOCIAL_FIELD_TEXTS: [&str; 33] = [
    "page", // Page
    "self", // SelfView
    "friendship", // Friendship
    "revision", // Revision
    "rows", // Rows
    "slot", // Slot
    "image_path", // ImagePath
    "entries", // Entries
    "own_note", // OwnNote
    "note", // Note
    "own", // Own
    "diary_title", // DiaryTitle
    "visited_at", // VisitedAt
    "available", // Available
    "thread", // Thread
    "published", // Published
    "has_more", // HasMore
    "messages", // Messages
    "text", // Text
    "goods_title", // GoodsTitle
    "sent_at", // SentAt
    "sent", // Sent
    "lease", // Lease
    "duration_seconds", // DurationSeconds
    "ttl_seconds", // TtlSeconds
    "nearby", // Nearby
    "notify", // Notify
    "remaining_seconds", // RemainingSeconds
    "clusters", // Clusters
    "count", // Count
    "band", // Band
    "direction", // Direction
    "stopped", // Stopped
];

impl SocialField {
    pub const fn getText(self) -> &'static str {
        SOCIAL_FIELD_TEXTS[self as usize]
    }
}

/// Keys read from a page item when its public snapshot is made.
#[derive(Clone, Copy, Debug)]
pub enum PageItemField {
    Removed,
    File,
    Preview,
    BackendAssetId,
    Source,
    Caption,
    HorizontalPosition,
    VerticalPosition,
    Size,
    Rotation,
}

impl PageItemField {
    pub const fn getText(self) -> &'static str {
        match self {
            PageItemField::Removed => "removed",
            PageItemField::File => "file",
            PageItemField::Preview => "preview",
            PageItemField::BackendAssetId => "backendAssetId",
            PageItemField::Source => "source",
            PageItemField::Caption => "caption",
            PageItemField::HorizontalPosition => "x",
            PageItemField::VerticalPosition => "y",
            PageItemField::Size => "size",
            PageItemField::Rotation => "rotation",
        }
    }
}

/// Sample polaroids a page may show (`frontend/assets/samples/<name>.jpg`).
pub const SAMPLE_PHOTO_SOURCES: [&str; 2] = ["theater", "photozone"];
pub const SAMPLE_PHOTO_EXTENSION: &str = ".jpg";

/// Pieces of `/api/collectors/diaries/{id}/image/{slot}?revision=…`.
#[derive(Clone, Copy, Debug)]
pub enum CollectorPath {
    DiariesPrefix,
    ImageSegment,
    RevisionQuery,
}

impl CollectorPath {
    pub const fn getText(self) -> &'static str {
        match self {
            CollectorPath::DiariesPrefix => "/api/collectors/diaries/",
            CollectorPath::ImageSegment => "/image/",
            CollectorPath::RevisionQuery => "?revision=",
        }
    }
}

/// Numeric limits of the collectors area.
#[derive(Clone, Copy, Debug)]
pub enum SocialLimit {
    FriendRequestsPerDay,
    MessagesPerMinute,
    MessagesPerPage,
    GuestbookEntries,
    ListedVisits,
    NearbyCollectors,
    CaptionCharacters,
    GoodsTitleCharacters,
    NoteCharacters,
    MessageCharacters,
    GoodsSlots,
    AssetIdentifierCharacters,
    AttachmentIdentifierCharacters,
}

/// Values in the same order as the variants above.
const SOCIAL_LIMIT_VALUES: [i64; 13] = [
    20, // FriendRequestsPerDay
    15, // MessagesPerMinute
    50, // MessagesPerPage
    50, // GuestbookEntries
    50, // ListedVisits
    60, // NearbyCollectors
    70, // CaptionCharacters
    300, // GoodsTitleCharacters
    300, // NoteCharacters
    1000, // MessageCharacters
    160, // GoodsSlots
    80, // AssetIdentifierCharacters
    64, // AttachmentIdentifierCharacters
];

impl SocialLimit {
    pub const fn getValue(self) -> i64 {
        SOCIAL_LIMIT_VALUES[self as usize]
    }

    pub const fn getCount(self) -> usize {
        self.getValue() as usize
    }
}

/// How a snapshot keeps one placement number: (default, lowest, highest),
/// the Python API's `num(item, key, default, lower, upper)`.
pub const SNAPSHOT_X_RULE: (i64, i64, i64) = (15, 0, 100);
pub const SNAPSHOT_Y_RULE: (i64, i64, i64) = (20, 0, 100);
pub const SNAPSHOT_SIZE_RULE: (i64, i64, i64) = (25, 10, 90);
pub const SNAPSHOT_ROTATION_RULE: (i64, i64, i64) = (0, -180, 180);
