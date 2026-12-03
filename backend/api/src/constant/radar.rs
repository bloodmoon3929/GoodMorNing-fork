//! Numbers of the radar (근처 알림), the same as the Python `nearby.py`.

#[derive(Clone, Copy, Debug)]
pub enum RadarLimit {
    /// Seconds without a heartbeat before sharing ends.
    TtlSeconds,
    /// Sharing length when the app sends none (15 minutes).
    DefaultDurationSeconds,
    /// Seconds a start is remembered for the restart limit and capacity.
    StartMemorySeconds,
    /// Seconds between two "someone is nearby" alerts.
    NotifyCooldownSeconds,
    /// Collectors that may have started sharing within the memory window.
    Capacity,
    /// Seconds before sharing may be turned on again.
    RestartSeconds,
    /// Seconds between two position updates.
    UpdateSeconds,
    /// Bytes in one radar request body.
    BodyBytes,
    /// Polls of one `watch` request (about 10 seconds in total).
    WatchRounds,
    /// Milliseconds between two polls of `watch`.
    WatchPauseMilliseconds,
    /// Seconds between two deletions of expired presence rows.
    CleanupSeconds,
    /// Random bytes in a lease (32 url-safe characters).
    LeaseBytes,
    LeaseCharacters,
    /// Hex digits of a watch revision.
    RevisionHexDigits,
}

/// Values in the same order as the variants above.
const RADAR_LIMIT_VALUES: [i64; 14] = [
    90, // TtlSeconds
    900, // DefaultDurationSeconds
    900, // StartMemorySeconds
    600, // NotifyCooldownSeconds
    2048, // Capacity
    10, // RestartSeconds
    20, // UpdateSeconds
    1024, // BodyBytes
    20, // WatchRounds
    500, // WatchPauseMilliseconds
    60, // CleanupSeconds
    24, // LeaseBytes
    32, // LeaseCharacters
    64, // RevisionHexDigits
];

impl RadarLimit {
    pub const fn getValue(self) -> i64 {
        RADAR_LIMIT_VALUES[self as usize]
    }

    pub const fn getCount(self) -> usize {
        self.getValue() as usize
    }
}

/// Sharing lengths the app may pick; 0 means "while the app stays open".
pub const RADAR_DURATIONS: [i64; 9] = [0, 900, 1800, 3600, 7200, 10800, 18000, 36000, 86400];

pub const EARTH_RADIUS_METERS: f64 = 6_371_000.0;
/// Farthest collector counted as nearby.
pub const NEARBY_METERS: f64 = 1000.0;
/// Upper edges of distance bands 0 and 1 (band 2 reaches `NEARBY_METERS`).
pub const BAND_EDGES_METERS: [f64; 2] = [300.0, 600.0];
/// No direction is shown closer than max(floor, combined accuracy + margin).
pub const DIRECTION_FLOOR_METERS: f64 = 150.0;
pub const DIRECTION_MARGIN_METERS: f64 = 140.0;
pub const COMPASS_SECTORS: u8 = 8;
pub const SECTOR_DEGREES: f64 = 45.0;
pub const FULL_TURN_DEGREES: f64 = 360.0;
/// Positions are kept to 3 decimals (about 100 m), as the Python API did.
pub const COORDINATE_SCALE: f64 = 1000.0;
pub const LATITUDE_LIMIT: f64 = 90.0;
pub const LONGITUDE_LIMIT: f64 = 180.0;
pub const ACCURACY_LIMIT_METERS: f64 = 250.0;
/// Slack on the latitude pre-filter before exact distances are measured.
pub const NEIGHBOR_SEARCH_MARGIN: f64 = 1.01;

/// Label the watch revision key is derived with from the access key.
pub const WATCH_KEY_LABEL: &str = "goodmorning-radar-watch";
