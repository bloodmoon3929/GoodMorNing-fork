//! `presence` (UNLOGGED): who shares their radar position right now, and
//! `presence_marks`: recent starts and alerts, kept across stop/start.

use sqlx::PgPool;
use uuid::Uuid;

use crate::model::{PresenceEntry, RadarNeighbor, RadarPosition};

type PresenceRow = (Vec<u8>, String, Option<f64>, Option<f64>, f64, Option<f64>, Option<f64>);
type NeighborRow = (Uuid, f64, f64, f64);

pub struct PresenceRepository<'pool> {
    databasePool: &'pool PgPool,
}

impl<'pool> PresenceRepository<'pool> {
    pub fn new(databasePool: &'pool PgPool) -> Self {
        Self { databasePool }
    }

    /// Seconds since this member last turned sharing on, if remembered.
    pub async fn readSecondsSinceStart(&self, userId: Uuid) -> Result<Option<f64>, sqlx::Error> {
        let row: Option<(Option<f64>,)> = sqlx::query_as(
            "SELECT EXTRACT(EPOCH FROM now() - started_at)::float8 FROM presence_marks WHERE user_id = $1",
        )
        .bind(userId)
        .fetch_optional(self.databasePool)
        .await?;
        Ok(row.and_then(|(seconds,)| seconds))
    }

    /// Members who turned sharing on within the last `windowSeconds`.
    pub async fn countRecentStarts(&self, windowSeconds: i64) -> Result<i64, sqlx::Error> {
        let (startCount,): (i64,) = sqlx::query_as(
            "SELECT count(*) FROM presence_marks WHERE started_at > now() - make_interval(secs => $1)",
        )
        .bind(windowSeconds as f64)
        .fetch_one(self.databasePool)
        .await?;
        Ok(startCount)
    }

    /// Replaces the member's presence with a fresh one (no position yet)
    /// and remembers the start. `durationSeconds` 0 means no deadline.
    pub async fn beginPresence(&self, userId: Uuid, sessionHash: &[u8], lease: &str, (durationSeconds, ttlSeconds): (i64, i64)) -> Result<(), sqlx::Error> {
        let mut transaction = self.databasePool.begin().await?;
        sqlx::query(
            "INSERT INTO presence(user_id, session_hash, lease, deadline, expires_at)
             SELECT $1, $2, $3, d.deadline, least(d.deadline, now() + make_interval(secs => $5::float8))
             FROM (SELECT CASE WHEN $4::float8 > 0 THEN now() + make_interval(secs => $4::float8) END AS deadline) d
             ON CONFLICT (user_id) DO UPDATE SET session_hash = excluded.session_hash, lease = excluded.lease,
                 latitude = NULL, longitude = NULL, accuracy = DEFAULT, started_at = now(),
                 deadline = excluded.deadline, last_update_at = NULL, updated_at = now(), expires_at = excluded.expires_at",
        )
        .bind(userId).bind(sessionHash).bind(lease).bind(durationSeconds as f64).bind(ttlSeconds as f64)
        .execute(&mut *transaction).await?;
        rememberStart(&mut transaction, userId).await?;
        transaction.commit().await
    }

    /// The member's presence while it has not expired.
    pub async fn findLivePresence(&self, userId: Uuid) -> Result<Option<PresenceEntry>, sqlx::Error> {
        let row: Option<PresenceRow> = sqlx::query_as(
            "SELECT session_hash, lease, latitude::float8, longitude::float8, accuracy,
                    EXTRACT(EPOCH FROM deadline - now())::float8,
                    EXTRACT(EPOCH FROM now() - last_update_at)::float8
             FROM presence WHERE user_id = $1 AND expires_at > now()",
        )
        .bind(userId)
        .fetch_optional(self.databasePool)
        .await?;
        Ok(row.map(convertPresenceRow))
    }

    /// Stores a rounded position and extends the heartbeat.
    pub async fn recordPosition(&self, userId: Uuid, position: RadarPosition, accuracy: f64, ttlSeconds: i64) -> Result<(), sqlx::Error> {
        sqlx::query(
            "UPDATE presence SET latitude = $2::float8::numeric, longitude = $3::float8::numeric, accuracy = $4,
                 last_update_at = now(), updated_at = now(),
                 expires_at = least(deadline, now() + make_interval(secs => $5))
             WHERE user_id = $1",
        )
        .bind(userId).bind(position.getLatitude()).bind(position.getLongitude()).bind(accuracy).bind(ttlSeconds as f64)
        .execute(self.databasePool)
        .await?;
        Ok(())
    }

    /// Every other live presence that has a position, roughly within
    /// `latitudeWindow` degrees of `around` (exact distance is checked later).
    pub async fn listNeighbors(&self, userId: Uuid, around: RadarPosition, latitudeWindow: f64) -> Result<Vec<RadarNeighbor>, sqlx::Error> {
        let rows: Vec<NeighborRow> = sqlx::query_as(
            "SELECT user_id, latitude::float8, longitude::float8, accuracy FROM presence
             WHERE user_id <> $1 AND expires_at > now() AND latitude IS NOT NULL
               AND abs(latitude::float8 - $2) <= $3
             ORDER BY user_id",
        )
        .bind(userId).bind(around.getLatitude()).bind(latitudeWindow)
        .fetch_all(self.databasePool)
        .await?;
        Ok(rows.into_iter().map(|(neighborId, latitude, longitude, accuracy)| {
            RadarNeighbor::new(neighborId, RadarPosition::new(latitude, longitude), accuracy)
        }).collect())
    }

    /// True (and remembers now) when no alert was given within the cooldown.
    pub async fn claimAlert(&self, userId: Uuid, cooldownSeconds: i64) -> Result<bool, sqlx::Error> {
        let claimed: Option<(i32,)> = sqlx::query_as(
            "INSERT INTO presence_marks(user_id, alerted_at) VALUES($1, now())
             ON CONFLICT (user_id) DO UPDATE SET alerted_at = now()
             WHERE presence_marks.alerted_at IS NULL OR presence_marks.alerted_at <= now() - make_interval(secs => $2)
             RETURNING 1",
        )
        .bind(userId)
        .bind(cooldownSeconds as f64)
        .fetch_optional(self.databasePool)
        .await?;
        Ok(claimed.is_some())
    }

    /// Ends sharing when the session and lease match.
    pub async fn endPresence(&self, userId: Uuid, sessionHash: &[u8], lease: &str) -> Result<(), sqlx::Error> {
        sqlx::query("DELETE FROM presence WHERE user_id = $1 AND session_hash = $2 AND lease = $3")
            .bind(userId).bind(sessionHash).bind(lease)
            .execute(self.databasePool)
            .await?;
        Ok(())
    }

    /// Forgets everything about the member's radar (logout, deletion).
    pub async fn removeUserPresence(&self, userId: Uuid) -> Result<(), sqlx::Error> {
        let mut transaction = self.databasePool.begin().await?;
        sqlx::query("DELETE FROM presence WHERE user_id = $1").bind(userId).execute(&mut *transaction).await?;
        sqlx::query("DELETE FROM presence_marks WHERE user_id = $1").bind(userId).execute(&mut *transaction).await?;
        transaction.commit().await
    }

    /// Deletes expired presence and marks nobody needs any more.
    pub async fn deleteExpired(&self, startMemorySeconds: i64, cooldownSeconds: i64) -> Result<u64, sqlx::Error> {
        let removed = sqlx::query("DELETE FROM presence WHERE expires_at <= now()").execute(self.databasePool).await?;
        sqlx::query(
            "DELETE FROM presence_marks
             WHERE (started_at IS NULL OR started_at <= now() - make_interval(secs => $1))
               AND (alerted_at IS NULL OR alerted_at <= now() - make_interval(secs => $2))",
        )
        .bind(startMemorySeconds as f64).bind(cooldownSeconds as f64)
        .execute(self.databasePool)
        .await?;
        Ok(removed.rows_affected())
    }
}

async fn rememberStart(transaction: &mut sqlx::Transaction<'_, sqlx::Postgres>, userId: Uuid) -> Result<(), sqlx::Error> {
    sqlx::query(
        "INSERT INTO presence_marks(user_id, started_at) VALUES($1, now())
         ON CONFLICT (user_id) DO UPDATE SET started_at = now()",
    )
    .bind(userId)
    .execute(&mut **transaction)
    .await?;
    Ok(())
}

fn convertPresenceRow((sessionHash, lease, latitude, longitude, accuracy, remaining, sinceUpdate): PresenceRow) -> PresenceEntry {
    let position = latitude.zip(longitude).map(|(latitude, longitude)| RadarPosition::new(latitude, longitude));
    PresenceEntry::new(sessionHash, lease, (position, accuracy), (remaining, sinceUpdate))
}
