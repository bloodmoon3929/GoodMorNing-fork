use uuid::Uuid;

/// A rounded position in degrees.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RadarPosition {
    latitude: f64,
    longitude: f64,
}

impl RadarPosition {
    pub fn new(latitude: f64, longitude: f64) -> Self {
        Self { latitude, longitude }
    }

    pub fn getLatitude(&self) -> f64 {
        self.latitude
    }

    pub fn getLongitude(&self) -> f64 {
        self.longitude
    }
}

/// Another sharing collector's position and accuracy.
#[derive(Clone, Copy, Debug)]
pub struct RadarNeighbor {
    userId: Uuid,
    position: RadarPosition,
    accuracy: f64,
}

impl RadarNeighbor {
    pub fn new(userId: Uuid, position: RadarPosition, accuracy: f64) -> Self {
        Self { userId, position, accuracy }
    }

    pub fn getUserId(&self) -> Uuid {
        self.userId
    }

    pub fn getPosition(&self) -> RadarPosition {
        self.position
    }

    pub fn getAccuracy(&self) -> f64 {
        self.accuracy
    }
}

/// A live `presence` row of the caller.
#[derive(Clone, Debug)]
pub struct PresenceEntry {
    sessionHash: Vec<u8>,
    lease: String,
    position: Option<RadarPosition>,
    accuracy: f64,
    remainingSeconds: Option<f64>,
    secondsSinceUpdate: Option<f64>,
}

impl PresenceEntry {
    pub fn new(sessionHash: Vec<u8>, lease: String, (position, accuracy): (Option<RadarPosition>, f64), (remainingSeconds, secondsSinceUpdate): (Option<f64>, Option<f64>)) -> Self {
        Self { sessionHash, lease, position, accuracy, remainingSeconds, secondsSinceUpdate }
    }

    pub fn getSessionHash(&self) -> &[u8] {
        &self.sessionHash
    }

    pub fn getLease(&self) -> &str {
        &self.lease
    }

    pub fn getPosition(&self) -> Option<RadarPosition> {
        self.position
    }

    pub fn getAccuracy(&self) -> f64 {
        self.accuracy
    }

    /// Seconds until the chosen sharing length ends; `None` when unlimited.
    pub fn getRemainingSeconds(&self) -> Option<f64> {
        self.remainingSeconds
    }

    /// Seconds since the last position; `None` before the first one.
    pub fn getSecondsSinceUpdate(&self) -> Option<f64> {
        self.secondsSinceUpdate
    }
}

/// One anonymous radar bin: distance band, compass sector and how many.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RadarCluster {
    band: u8,
    direction: Option<u8>,
    count: i64,
}

impl RadarCluster {
    pub fn new(band: u8, direction: Option<u8>, count: i64) -> Self {
        Self { band, direction, count }
    }

    pub fn getBand(&self) -> u8 {
        self.band
    }

    pub fn getDirection(&self) -> Option<u8> {
        self.direction
    }

    pub fn getCount(&self) -> i64 {
        self.count
    }
}
