//! Radar geometry and tokens, the same formulas as the Python `nearby.py`:
//! haversine distance, an 8-way compass fixed to north, distance bands
//! 300/600/1000 m, no direction for close or uncertain fixes, and an HMAC
//! revision that lets `watch` tell whether anything visible changed.

use std::collections::BTreeMap;

use base64::Engine as _;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use hmac::{Hmac, KeyInit, Mac};
use sha2::Sha256;
use uuid::Uuid;

use crate::constant::{
    BAND_EDGES_METERS, COMPASS_SECTORS, COORDINATE_SCALE, DIRECTION_FLOOR_METERS, DIRECTION_MARGIN_METERS,
    EARTH_RADIUS_METERS, FULL_TURN_DEGREES, NEARBY_METERS, RadarLimit, SECTOR_DEGREES, SocialField, WATCH_KEY_LABEL,
};
use crate::model::{RadarCluster, RadarNeighbor, RadarPosition};

type HmacSha256 = Hmac<Sha256>;

/// Sort key of "no direction", placed before sector 0 as in Python.
const NO_DIRECTION_ORDER: i16 = -1;
const HALF: f64 = 2.0;

/// Great-circle distance in meters.
pub fn measureDistance(from: RadarPosition, to: RadarPosition) -> f64 {
    let fromLatitude = from.getLatitude().to_radians();
    let toLatitude = to.getLatitude().to_radians();
    let latitudeDelta = toLatitude - fromLatitude;
    let longitudeDelta = (to.getLongitude() - from.getLongitude()).to_radians();
    let haversine = (latitudeDelta / HALF).sin().powi(2)
        + fromLatitude.cos() * toLatitude.cos() * (longitudeDelta / HALF).sin().powi(2);
    EARTH_RADIUS_METERS * HALF * haversine.sqrt().min(1.0).asin()
}

/// Clockwise eight-way compass: 0 = N, 2 = E, 4 = S, 6 = W.
pub fn findCompassSector(from: RadarPosition, to: RadarPosition) -> u8 {
    let fromLatitude = from.getLatitude().to_radians();
    let toLatitude = to.getLatitude().to_radians();
    let longitudeDelta = (to.getLongitude() - from.getLongitude()).to_radians();
    let east = longitudeDelta.sin() * toLatitude.cos();
    let north = fromLatitude.cos() * toLatitude.sin() - fromLatitude.sin() * toLatitude.cos() * longitudeDelta.cos();
    let bearing = east.atan2(north).to_degrees().rem_euclid(FULL_TURN_DEGREES);
    let sector = ((bearing + SECTOR_DEGREES / HALF) / SECTOR_DEGREES).floor() as u8;
    sector % COMPASS_SECTORS
}

/// 0 up to 300 m, 1 up to 600 m, 2 beyond.
pub fn findDistanceBand(meters: f64) -> u8 {
    let band = BAND_EDGES_METERS.iter().position(|edge| meters <= *edge).unwrap_or(BAND_EDGES_METERS.len());
    band as u8
}

/// The sector, or `None` when the distance is within the combined
/// uncertainty of both fixes (never closer than 150 m).
pub fn findDirection(from: (RadarPosition, f64), to: (RadarPosition, f64), meters: f64) -> Option<u8> {
    let uncertainty = from.1.hypot(to.1) + DIRECTION_MARGIN_METERS;
    if meters <= DIRECTION_FLOOR_METERS.max(uncertainty) {
        return None;
    }
    Some(findCompassSector(from.0, to.0))
}

pub fn isWithinNearby(from: RadarPosition, to: RadarPosition) -> bool {
    measureDistance(from, to) <= NEARBY_METERS
}

/// Anonymous bins of the neighbors within 1 km, sorted by band, then
/// direction (no direction first).
pub fn buildClusters(position: RadarPosition, accuracy: f64, neighbors: &[RadarNeighbor]) -> Vec<RadarCluster> {
    let mut bins: BTreeMap<(u8, i16), i64> = BTreeMap::new();
    for neighbor in neighbors {
        let meters = measureDistance(position, neighbor.getPosition());
        if meters > NEARBY_METERS {
            continue;
        }
        let direction = findDirection((position, accuracy), (neighbor.getPosition(), neighbor.getAccuracy()), meters);
        let sortKey = (findDistanceBand(meters), direction.map_or(NO_DIRECTION_ORDER, i16::from));
        *bins.entry(sortKey).or_default() += 1;
    }
    bins.into_iter()
        .map(|((band, direction), count)| RadarCluster::new(band, u8::try_from(direction).ok(), count))
        .collect()
}

/// Positions are kept to three decimals.
pub fn roundCoordinate(degrees: f64) -> f64 {
    (degrees * COORDINATE_SCALE).round() / COORDINATE_SCALE
}

/// The key watch revisions are signed with, derived from the access key so
/// every API process computes the same revision.
pub fn deriveWatchKey(accessKey: &str) -> Vec<u8> {
    let mut mac = HmacSha256::new_from_slice(accessKey.as_bytes()).expect("HMAC accepts any key length");
    mac.update(WATCH_KEY_LABEL.as_bytes());
    mac.finalize().into_bytes().to_vec()
}

/// HMAC-SHA256 over `[lease, visible users, clusters]` written exactly as
/// Python's `json.dumps(..., separators=(',', ':'))`.
pub fn calculateWatchRevision(watchKey: &[u8], lease: &str, visibleUsers: &[String], clusters: &[RadarCluster]) -> String {
    let clusterTexts: Vec<String> = clusters.iter().map(formatClusterForRevision).collect();
    let payload = format!(
        "[{},{},[{}]]",
        serde_json::Value::from(lease),
        serde_json::Value::from(visibleUsers.to_vec()),
        clusterTexts.join(",")
    );
    let mut mac = HmacSha256::new_from_slice(watchKey).expect("HMAC accepts any key length");
    mac.update(payload.as_bytes());
    hex::encode(mac.finalize().into_bytes())
}

fn formatClusterForRevision(cluster: &RadarCluster) -> String {
    let direction = serde_json::Value::from(cluster.getDirection());
    format!(
        "{{\"{}\":{},\"{}\":{direction},\"{}\":{}}}",
        SocialField::Band.getText(),
        cluster.getBand(),
        SocialField::Direction.getText(),
        SocialField::Count.getText(),
        cluster.getCount()
    )
}

/// A new lease: 24 random bytes as 32 url-safe characters, like Python's
/// `secrets.token_urlsafe(24)`.
pub fn issueLease() -> String {
    let randomBytes: Vec<u8> = [Uuid::new_v4(), Uuid::new_v4()].iter().flat_map(|value| *value.as_bytes()).collect();
    URL_SAFE_NO_PAD.encode(&randomBytes[..RadarLimit::LeaseBytes.getCount()])
}

pub fn isLeaseShape(leaseText: &str) -> bool {
    leaseText.len() == RadarLimit::LeaseCharacters.getCount()
        && leaseText.bytes().all(|byte| byte.is_ascii_alphanumeric() || byte == b'-' || byte == b'_')
}

/// Empty (first watch) or 64 lowercase hex digits.
pub fn isRevisionShape(revisionText: &str) -> bool {
    revisionText.is_empty()
        || (revisionText.len() == RadarLimit::RevisionHexDigits.getCount()
            && revisionText.bytes().all(|byte| matches!(byte, b'0'..=b'9' | b'a'..=b'f')))
}

/// Constant-time comparison of two secrets.
pub fn isSameSecret(left: &[u8], right: &[u8]) -> bool {
    left.len() == right.len() && left.iter().zip(right).fold(0u8, |difference, (a, b)| difference | (a ^ b)) == 0
}

#[cfg(test)]
mod tests {
    use super::*;

    const ORIGIN: (f64, f64) = (37.566, 126.978);

    fn at((latitude, longitude): (f64, f64)) -> RadarPosition {
        RadarPosition::new(latitude, longitude)
    }

    #[test]
    fn distanceAndSectorMatchPython() {
        // Values from nearby.py's distance() and sector() with the same inputs.
        let expected = [
            ((37.568, 126.978), 222.38985328853778, 0),
            ((37.566, 126.981), 264.4164999533875, 2),
            ((37.562, 126.975), 517.4445158960293, 5),
            ((37.575, 126.978), 1000.7543398012493, 0),
            ((37.570, 126.983), 626.1229167334361, 1),
        ];
        for (point, meters, sector) in expected {
            assert!((measureDistance(at(ORIGIN), at(point)) - meters).abs() < 1e-6, "{point:?}");
            assert_eq!(findCompassSector(at(ORIGIN), at(point)), sector, "{point:?}");
        }
        assert_eq!(measureDistance(at(ORIGIN), at(ORIGIN)), 0.0);
    }

    #[test]
    fn bandsFollowThe300And600MeterEdges() {
        assert_eq!([findDistanceBand(0.0), findDistanceBand(300.0), findDistanceBand(300.1)], [0, 0, 1]);
        assert_eq!([findDistanceBand(600.0), findDistanceBand(600.5), findDistanceBand(1000.0)], [1, 2, 2]);
    }

    #[test]
    fn directionIsHiddenForCloseOrUncertainFixes() {
        let (here, east) = (at(ORIGIN), at((37.566, 126.981)));
        assert_eq!(findDirection((here, 10.0), (east, 10.0), 150.0), None);
        assert_eq!(findDirection((here, 10.0), (east, 10.0), 264.4), Some(2));
        // hypot(100, 100) + 140 = 281.4 m: 264 m is too close to tell.
        assert_eq!(findDirection((here, 100.0), (east, 100.0), 264.4), None);
    }

    #[test]
    fn clustersAreGroupedAndSortedLikePython() {
        let neighbor = |point, accuracy| RadarNeighbor::new(Uuid::new_v4(), at(point), accuracy);
        let neighbors = [
            neighbor((37.570, 126.983), 20.0),
            neighbor((37.566, 126.981), 20.0),
            neighbor((37.5665, 126.9785), 20.0),
            neighbor((37.566, 126.981), 20.0),
            neighbor((37.575, 126.978), 20.0),
        ];
        let clusters = buildClusters(at(ORIGIN), 20.0, &neighbors);
        let expected = vec![RadarCluster::new(0, None, 1), RadarCluster::new(0, Some(2), 2), RadarCluster::new(2, Some(1), 1)];
        assert_eq!(clusters, expected);
    }

    #[test]
    fn watchRevisionMatchesPythonHmac() {
        // hmac.new(b'secret-key', json.dumps(["lease123", ["a", "b"], [{"band": 0,
        //   "direction": None, "count": 1}, {"band": 2, "direction": 3, "count": 2}]],
        //   separators=(',', ':')).encode(), sha256).hexdigest()
        let clusters = [RadarCluster::new(0, None, 1), RadarCluster::new(2, Some(3), 2)];
        let users = ["a".to_owned(), "b".to_owned()];
        let revision = calculateWatchRevision(b"secret-key", "lease123", &users, &clusters);
        assert_eq!(revision, "12776e9a07b12714e49d66fe2628c4b8fa98f02992050e5b23780b4789a4f61f");
        assert_ne!(revision, calculateWatchRevision(b"secret-key", "lease123", &users, &clusters[..1]));
    }

    #[test]
    fn leasesAndRevisionsHaveTheirShapes() {
        let lease = issueLease();
        assert!(isLeaseShape(&lease), "{lease}");
        assert_ne!(lease, issueLease());
        assert!(!isLeaseShape("short") && !isLeaseShape(&"a+".repeat(16)));
        assert!(isRevisionShape("") && isRevisionShape(&"a".repeat(64)) && !isRevisionShape(&"A".repeat(64)));
        assert_eq!(roundCoordinate(37.56649), 37.566);
        assert_eq!(roundCoordinate(-126.97851), -126.979);
    }
}
