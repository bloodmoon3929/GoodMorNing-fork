//! Every numeric limit the API enforces, in one place.

#[derive(Clone, Copy, Debug)]
pub enum Limit {
    /// Stickers on one diary page.
    PageStickers,
    /// Polaroids on one diary page.
    PagePhotos,
    /// Bytes in one saved page document.
    PageBodyBytes,
    /// Nesting depth walked when checking file references in a page.
    PageNestingDepth,
    /// Characters in a diary, cover or safe name.
    TitleCharacters,
    /// Diaries a collector can own (the first one included).
    DiariesPerOwner,
    /// Highest page number in a diary.
    PageNumberMaximum,
    /// Days a visitor token stays valid after it was issued.
    VisitorTokenDays,
    /// Seconds a visitor token may be dated in the future (clock skew).
    VisitorTokenSkewSeconds,
    /// Hours of inactivity that end a member session.
    SessionIdleHours,
    /// Characters after the `member.` prefix of a member token.
    MemberSecretCharacters,
    /// Bytes in one uploaded photo or notebook attachment.
    UploadBytes,
    /// Bytes in one text field of a multipart form.
    FormTextBytes,
    /// Fields in one multipart form.
    FormFields,
    /// Pixels in an uploaded photo before resizing.
    PhotoPixels,
    /// Longest side of a stored photo (larger photos are shrunk to fit).
    PhotoLongestSide,
    /// Shortest side a photo must keep after resizing.
    PhotoShortestSide,
    /// Frames in an animated GIF polaroid.
    GifFrames,
    /// Characters in a sticker or photo name.
    NameCharacters,
    /// Sticker jobs waiting in the queue before new ones are refused.
    QueuedJobs,
    /// Jobs listed by `/api/jobs`.
    ListedJobs,
    /// Days an entry stays in the bin before the next midnight purge.
    TrashDays,
    /// Hours Korea is ahead of UTC (no daylight saving), for midnight purges.
    KoreaUtcOffsetHours,
    /// Seconds to wait for the AI worker's preview.
    PreviewTimeoutSeconds,
    /// Milliseconds to wait for the AI worker's health report.
    HealthTimeoutMilliseconds,
    /// Characters in the goods fields sent with a sticker.
    GoodsSearchIdCharacters,
    GoodsCandidateIdCharacters,
    GoodsUrlCharacters,
    GoodsTitleCharacters,
    GoodsBarcodeCharacters,
    /// Bytes of a GLB header (magic, version, length).
    GlbHeaderBytes,
    /// The only GLB container version accepted.
    GlbVersion,
}

/// Values in the same order as the variants above.
const LIMIT_VALUES: [i64; 32] = [
    60, // PageStickers
    100, // PagePhotos
    512 * 1024, // PageBodyBytes
    20, // PageNestingDepth
    24, // TitleCharacters
    25, // DiariesPerOwner
    9999, // PageNumberMaximum
    30, // VisitorTokenDays
    60, // VisitorTokenSkewSeconds
    24, // SessionIdleHours
    43, // MemberSecretCharacters
    16 * 1024 * 1024, // UploadBytes
    4096, // FormTextBytes
    20, // FormFields
    24_000_000, // PhotoPixels
    1600, // PhotoLongestSide
    32, // PhotoShortestSide
    120, // GifFrames
    60, // NameCharacters
    4, // QueuedJobs
    30, // ListedJobs
    7, // TrashDays
    9, // KoreaUtcOffsetHours
    120, // PreviewTimeoutSeconds
    1000, // HealthTimeoutMilliseconds
    64, // GoodsSearchIdCharacters
    100, // GoodsCandidateIdCharacters
    2048, // GoodsUrlCharacters
    300, // GoodsTitleCharacters
    14, // GoodsBarcodeCharacters
    20, // GlbHeaderBytes
    2, // GlbVersion
];

impl Limit {
    pub const fn getValue(self) -> i64 {
        LIMIT_VALUES[self as usize]
    }

    pub const fn getCount(self) -> usize {
        self.getValue() as usize
    }
}

/// Seconds in one day, for token ages.
pub const SECONDS_PER_DAY: i64 = 86_400;

/// Seconds in one hour, for time-zone offsets.
pub const SECONDS_PER_HOUR: i64 = 3_600;

/// Smallest width or height of the crop box around the goods (0..1 units).
pub const MINIMUM_BOX_SIDE: f64 = 0.02;

/// Crop box used when the app sends none: `[x0, y0, x1, y1]`.
pub const DEFAULT_STICKER_BOX: [f64; 4] = [0.05, 0.05, 0.95, 0.95];

/// Preview box used when the app sends none (the whole photo).
pub const DEFAULT_PREVIEW_BOX: [f64; 4] = [0.0, 0.0, 1.0, 1.0];
