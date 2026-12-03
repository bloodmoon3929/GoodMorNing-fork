//! The radar (근처 알림) on the `presence` table, with the rules of the
//! Python `nearby.py`: allowed sharing lengths, a 10 s restart limit, a
//! capacity, a lease bound to the login session, one position per 20 s,
//! 90 s heartbeat expiry, anonymous bands/directions within 1 km, an alert
//! at most every 10 minutes, and a `watch` long-poll on an HMAC revision.

use std::time::Duration;

use serde_json::{Value, json};
use uuid::Uuid;

use crate::constant::{
    EARTH_RADIUS_METERS, ErrorMessage, NEARBY_METERS, NEIGHBOR_SEARCH_MARGIN, RADAR_DURATIONS, RadarLimit, SocialField,
};
use crate::error::{ApiError, ApiResult};
use crate::model::{Member, PresenceEntry, RadarCluster, RadarNeighbor, RadarPosition};
use crate::repository::PresenceRepository;
use crate::service::radar_math::{
    buildClusters, calculateWatchRevision, deriveWatchKey, isSameSecret, isWithinNearby, issueLease,
};
use crate::state::AppState;

pub struct RadarService<'state> {
    appState: &'state AppState,
    member: &'state Member,
}

/// What `watch` compares: the revision and what it was computed from.
struct RadarSnapshot {
    revision: String,
    clusters: Vec<RadarCluster>,
}

impl<'state> RadarService<'state> {
    pub fn new(appState: &'state AppState, member: &'state Member) -> Self {
        Self { appState, member }
    }

    /// `{lease, duration_seconds|null, ttl_seconds}`. Needs the location
    /// consent (400) and the distance/direction notice (409).
    pub async fn startSharing(&self, (consentGiven, noticeSeen): (bool, bool), durationSeconds: i64) -> ApiResult<Value> {
        if !consentGiven {
            return Err(ApiError::rejectUpload(ErrorMessage::RadarConsentRequired));
        }
        if !noticeSeen {
            return Err(ApiError::reportConflict(ErrorMessage::RadarNoticeRequired));
        }
        self.checkStartAllowed(durationSeconds).await?;
        let lease = issueLease();
        let timing = (durationSeconds, RadarLimit::TtlSeconds.getValue());
        self.presence().beginPresence(self.getUserId(), self.member.getSessionHash(), &lease, timing).await?;
        Ok(presentStart(&lease, durationSeconds))
    }

    /// Allowed length, restart limit, then capacity for members not started recently.
    async fn checkStartAllowed(&self, durationSeconds: i64) -> ApiResult<()> {
        if !RADAR_DURATIONS.contains(&durationSeconds) {
            return Err(ApiError::rejectInput(ErrorMessage::RadarDurationInvalid));
        }
        let sinceStart = self.presence().readSecondsSinceStart(self.getUserId()).await?;
        if sinceStart.is_some_and(|seconds| seconds < RadarLimit::RestartSeconds.getValue() as f64) {
            return Err(ApiError::throttle(ErrorMessage::RadarRestartTooSoon));
        }
        let rememberedStart = sinceStart.is_some_and(|seconds| seconds < RadarLimit::StartMemorySeconds.getValue() as f64);
        if !rememberedStart && self.isAtCapacity().await? {
            return Err(ApiError::reportBusy(ErrorMessage::RadarCapacityFull));
        }
        Ok(())
    }

    async fn isAtCapacity(&self) -> ApiResult<bool> {
        let recentStarts = self.presence().countRecentStarts(RadarLimit::StartMemorySeconds.getValue()).await?;
        Ok(recentStarts >= RadarLimit::Capacity.getValue())
    }

    /// `{nearby, notify, remaining_seconds, clusters, count}`.
    pub async fn updatePosition(&self, lease: &str, position: RadarPosition, accuracy: f64) -> ApiResult<Value> {
        let entry = self.findOwnEntry(lease).await?;
        if entry.getSecondsSinceUpdate().is_some_and(|seconds| seconds < RadarLimit::UpdateSeconds.getValue() as f64) {
            return Err(ApiError::throttle(ErrorMessage::RadarUpdateTooSoon));
        }
        self.presence().recordPosition(self.getUserId(), position, accuracy, RadarLimit::TtlSeconds.getValue()).await?;
        let neighbors = self.listNeighborsAround(position).await?;
        let clusters = buildClusters(position, accuracy, &neighbors);
        let nearby = !clusters.is_empty();
        let cooldown = RadarLimit::NotifyCooldownSeconds.getValue();
        let notify = nearby && self.presence().claimAlert(self.getUserId(), cooldown).await?;
        let remainingSeconds = entry.getRemainingSeconds().map(|seconds| seconds.max(0.0).trunc() as i64);
        Ok(presentUpdate((nearby, notify), remainingSeconds, &clusters))
    }

    /// Waits up to about 10 s for the visible collectors or their bins to
    /// change; `{revision, clusters, nearby}` when they did, else `{revision}`.
    pub async fn watchRadar(&self, lease: &str, knownRevision: &str) -> ApiResult<Value> {
        let pause = Duration::from_millis(RadarLimit::WatchPauseMilliseconds.getValue() as u64);
        for _ in 0..RadarLimit::WatchRounds.getValue() {
            let snapshot = self.readRadarSnapshot(lease).await?;
            if snapshot.revision != knownRevision {
                return Ok(presentWatch(&snapshot));
            }
            tokio::time::sleep(pause).await;
        }
        Ok(json!({ SocialField::Revision.getText(): knownRevision }))
    }

    /// Ends sharing when the lease is this login's; always `{stopped: true}`.
    pub async fn stopSharing(&self, lease: &str) -> ApiResult<Value> {
        self.presence().endPresence(self.getUserId(), self.member.getSessionHash(), lease).await?;
        Ok(json!({ SocialField::Stopped.getText(): true }))
    }

    /// Members sharing within 1 km of this member, while this member's own
    /// sharing (same login) has a position. Empty otherwise.
    pub async fn listVisibleUsers(&self) -> ApiResult<Vec<Uuid>> {
        let ownEntry = self.presence().findLivePresence(self.getUserId()).await?;
        let ownPosition = ownEntry
            .filter(|entry| isSameSecret(entry.getSessionHash(), self.member.getSessionHash()))
            .and_then(|entry| entry.getPosition());
        if let Some(position) = ownPosition {
            let neighbors = self.listNeighborsAround(position).await?;
            return Ok(neighbors.iter().map(RadarNeighbor::getUserId).collect());
        }
        Ok(Vec::new())
    }

    async fn readRadarSnapshot(&self, lease: &str) -> ApiResult<RadarSnapshot> {
        let entry = self.findOwnEntry(lease).await?;
        let position = entry.getPosition().ok_or(ApiError::reportConflict(ErrorMessage::RadarLeaseEnded))?;
        let neighbors = self.listNeighborsAround(position).await?;
        let clusters = buildClusters(position, entry.getAccuracy(), &neighbors);
        let visibleUsers: Vec<String> = neighbors.iter().map(|neighbor| neighbor.getUserId().to_string()).collect();
        let watchKey = deriveWatchKey(self.appState.getAppConfig().getAccessKey());
        let revision = calculateWatchRevision(&watchKey, lease, &visibleUsers, &clusters);
        Ok(RadarSnapshot { revision, clusters })
    }

    /// The caller's live presence when this login holds `lease`, else 409.
    async fn findOwnEntry(&self, lease: &str) -> ApiResult<PresenceEntry> {
        let leaseEnded = ApiError::reportConflict(ErrorMessage::RadarLeaseEnded);
        let entry = self.presence().findLivePresence(self.getUserId()).await?.ok_or(leaseEnded)?;
        let ownLogin = isSameSecret(entry.getSessionHash(), self.member.getSessionHash());
        if !ownLogin || !isSameSecret(entry.getLease().as_bytes(), lease.as_bytes()) {
            return Err(ApiError::reportConflict(ErrorMessage::RadarLeaseEnded));
        }
        Ok(entry)
    }

    /// Other sharing members with a position within 1 km, by user id.
    async fn listNeighborsAround(&self, position: RadarPosition) -> ApiResult<Vec<RadarNeighbor>> {
        let latitudeWindow = NEARBY_METERS / EARTH_RADIUS_METERS.to_radians() * NEIGHBOR_SEARCH_MARGIN;
        let candidates = self.presence().listNeighbors(self.getUserId(), position, latitudeWindow).await?;
        Ok(candidates.into_iter().filter(|neighbor| isWithinNearby(position, neighbor.getPosition())).collect())
    }

    fn getUserId(&self) -> Uuid {
        self.member.getUserId()
    }

    fn presence(&self) -> PresenceRepository<'state> {
        PresenceRepository::new(self.appState.getDatabasePool())
    }
}

/// Ends a member's radar completely (logout and account deletion call this).
pub async fn stopPresence(appState: &AppState, userId: Uuid) -> ApiResult<()> {
    PresenceRepository::new(appState.getDatabasePool()).removeUserPresence(userId).await?;
    Ok(())
}

/// Deletes expired presence rows (and marks nobody needs) every minute.
pub async fn runPresenceCleanupLoop(appState: AppState) {
    let mut ticker = tokio::time::interval(Duration::from_secs(RadarLimit::CleanupSeconds.getValue() as u64));
    loop {
        ticker.tick().await;
        if let Err(failure) = deleteExpiredPresence(&appState).await {
            eprintln!("presence cleanup failed: {:?}", failure.getErrorMessage());
        }
    }
}

pub async fn deleteExpiredPresence(appState: &AppState) -> ApiResult<u64> {
    let presenceRepository = PresenceRepository::new(appState.getDatabasePool());
    let startMemory = RadarLimit::StartMemorySeconds.getValue();
    Ok(presenceRepository.deleteExpired(startMemory, RadarLimit::NotifyCooldownSeconds.getValue()).await?)
}

pub fn presentClusters(clusters: &[RadarCluster]) -> Value {
    Value::Array(clusters.iter().map(|cluster| json!({
        SocialField::Band.getText(): cluster.getBand(),
        SocialField::Direction.getText(): cluster.getDirection(),
        SocialField::Count.getText(): cluster.getCount(),
    })).collect())
}

fn presentStart(lease: &str, durationSeconds: i64) -> Value {
    json!({
        SocialField::Lease.getText(): lease,
        SocialField::DurationSeconds.getText(): (durationSeconds > 0).then_some(durationSeconds),
        SocialField::TtlSeconds.getText(): RadarLimit::TtlSeconds.getValue(),
    })
}

fn presentUpdate((nearby, notify): (bool, bool), remainingSeconds: Option<i64>, clusters: &[RadarCluster]) -> Value {
    json!({
        SocialField::Nearby.getText(): nearby,
        SocialField::Notify.getText(): notify,
        SocialField::RemainingSeconds.getText(): remainingSeconds,
        SocialField::Clusters.getText(): presentClusters(clusters),
        SocialField::Count.getText(): clusters.iter().map(RadarCluster::getCount).sum::<i64>(),
    })
}

fn presentWatch(snapshot: &RadarSnapshot) -> Value {
    json!({
        SocialField::Revision.getText(): snapshot.revision,
        SocialField::Clusters.getText(): presentClusters(&snapshot.clusters),
        SocialField::Nearby.getText(): !snapshot.clusters.is_empty(),
    })
}
