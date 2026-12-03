//! Members as other collectors see them, their visits and guestbooks.
//! A collector counts only while they are a member with a finished profile
//! on the current terms and are not being deleted.

use chrono::{DateTime, Utc};
use sqlx::PgPool;
use uuid::Uuid;

use crate::constant::{CallerKind, FriendshipStatus, PolicyVersion};
use crate::model::{Collector, GuestbookEntry, VisitRecord};

type CollectorRow = (Uuid, Uuid, String);
type CardRow = (Uuid, Uuid, String, Option<String>);
type VisitRow = (Uuid, Uuid, String, DateTime<Utc>, bool, bool);
type GuestbookRow = (String, String, bool, String);

/// One row per visited collector (their latest visit), newest first, with
/// whether they are a friend and still publish a diary.
const VISITS_QUERY: &str = "SELECT * FROM (SELECT DISTINCT ON (u.id) u.id, u.public_id, COALESCE(u.display_name, ''), v.visited_at,
        EXISTS(SELECT 1 FROM friendships f WHERE f.status = $5
            AND f.user_a = least(v.visitor_id, u.id) AND f.user_b = greatest(v.visitor_id, u.id)),
        (u.kind = $2 AND NOT u.deleting AND u.profile_ready AND u.terms_version = $3 AND u.privacy_version = $3
         AND EXISTS(SELECT 1 FROM diaries pd JOIN diary_shares ps ON ps.diary_id = pd.id
             WHERE pd.owner_id = u.id AND ps.snapshot IS NOT NULL AND (ps.to_friends OR ps.on_radar)))
    FROM diary_visits v JOIN diaries d ON d.id = v.diary_id JOIN users u ON u.id = d.owner_id
    WHERE v.visitor_id = $1 ORDER BY u.id, v.visited_at DESC) latest
    ORDER BY visited_at DESC LIMIT $4";

pub struct CollectorRepository<'pool> {
    databasePool: &'pool PgPool,
}

impl<'pool> CollectorRepository<'pool> {
    pub fn new(databasePool: &'pool PgPool) -> Self {
        Self { databasePool }
    }

    pub async fn findByPublicId(&self, publicId: Uuid) -> Result<Option<Collector>, sqlx::Error> {
        let row: Option<CollectorRow> = sqlx::query_as(
            "SELECT id, public_id, COALESCE(display_name, '') FROM users
             WHERE public_id = $1 AND kind = $2 AND NOT deleting AND profile_ready
               AND terms_version = $3 AND privacy_version = $3",
        )
        .bind(publicId).bind(CallerKind::Member.getStoredText()).bind(PolicyVersion::Current.getText())
        .fetch_optional(self.databasePool)
        .await?;
        Ok(row.map(convertCollectorRow))
    }

    /// Cards (`collector`, published diary title) of the given members who
    /// publish a diary on the radar, by public id, at most `cardLimit`.
    pub async fn listRadarCards(&self, userIds: &[Uuid], cardLimit: i64) -> Result<Vec<(Collector, Option<String>)>, sqlx::Error> {
        let rows: Vec<CardRow> = sqlx::query_as(
            "SELECT u.id, u.public_id, COALESCE(u.display_name, ''), s.snapshot ->> 'title'
             FROM users u JOIN diaries d ON d.owner_id = u.id JOIN diary_shares s ON s.diary_id = d.id
             WHERE u.id = ANY($1) AND s.on_radar AND s.snapshot IS NOT NULL
               AND u.kind = $2 AND NOT u.deleting AND u.profile_ready
               AND u.terms_version = $3 AND u.privacy_version = $3
             ORDER BY u.public_id LIMIT $4",
        )
        .bind(userIds).bind(CallerKind::Member.getStoredText()).bind(PolicyVersion::Current.getText()).bind(cardLimit)
        .fetch_all(self.databasePool)
        .await?;
        Ok(rows.into_iter().map(|(userId, publicId, name, title)| (Collector::new(userId, publicId, name), title)).collect())
    }

    pub async fn recordVisit(&self, visitorId: Uuid, diaryId: Uuid) -> Result<(), sqlx::Error> {
        sqlx::query(
            "INSERT INTO diary_visits(visitor_id, diary_id) VALUES($1, $2)
             ON CONFLICT (visitor_id, diary_id) DO UPDATE SET visited_at = now()",
        )
        .bind(visitorId).bind(diaryId)
        .execute(self.databasePool)
        .await?;
        Ok(())
    }

    /// The collectors whose diaries the visitor opened, newest first, one row
    /// per collector, with friendship and publication flags.
    pub async fn listVisits(&self, visitorId: Uuid, visitLimit: i64) -> Result<Vec<VisitRecord>, sqlx::Error> {
        let rows: Vec<VisitRow> = sqlx::query_as(VISITS_QUERY
        )
        .bind(visitorId).bind(CallerKind::Member.getStoredText()).bind(PolicyVersion::Current.getText()).bind(visitLimit)
        .bind(FriendshipStatus::Accepted.getText())
        .fetch_all(self.databasePool)
        .await?;
        Ok(rows.into_iter().map(convertVisitRow).collect())
    }

    /// Notes left in one diary (`diaryId`) or in all diaries of `ownerId`.
    pub async fn listGuestbook(&self, scope: (Option<Uuid>, Uuid), viewerId: Uuid, entryLimit: i64) -> Result<Vec<GuestbookEntry>, sqlx::Error> {
        let rows: Vec<GuestbookRow> = sqlx::query_as(
            "SELECT COALESCE(u.display_name, ''), g.note, g.visitor_id = $3, d.title
             FROM guestbook g JOIN diaries d ON d.id = g.diary_id JOIN users u ON u.id = g.visitor_id
             WHERE d.owner_id = $2 AND ($1::uuid IS NULL OR g.diary_id = $1)
             ORDER BY g.updated_at DESC LIMIT $4",
        )
        .bind(scope.0).bind(scope.1).bind(viewerId).bind(entryLimit)
        .fetch_all(self.databasePool)
        .await?;
        Ok(rows.into_iter().map(|(name, note, own, title)| GuestbookEntry::new(name, note, own, title)).collect())
    }

    pub async fn readOwnNote(&self, diaryId: Uuid, visitorId: Uuid) -> Result<Option<String>, sqlx::Error> {
        let row: Option<(String,)> = sqlx::query_as("SELECT note FROM guestbook WHERE diary_id = $1 AND visitor_id = $2")
            .bind(diaryId).bind(visitorId)
            .fetch_optional(self.databasePool)
            .await?;
        Ok(row.map(|(note,)| note))
    }

    pub async fn saveNote(&self, diaryId: Uuid, visitorId: Uuid, note: &str) -> Result<(), sqlx::Error> {
        sqlx::query(
            "INSERT INTO guestbook(diary_id, visitor_id, note) VALUES($1, $2, $3)
             ON CONFLICT (diary_id, visitor_id) DO UPDATE SET note = excluded.note, updated_at = now()",
        )
        .bind(diaryId).bind(visitorId).bind(note)
        .execute(self.databasePool)
        .await?;
        Ok(())
    }

    pub async fn deleteNote(&self, diaryId: Uuid, visitorId: Uuid) -> Result<(), sqlx::Error> {
        sqlx::query("DELETE FROM guestbook WHERE diary_id = $1 AND visitor_id = $2")
            .bind(diaryId).bind(visitorId)
            .execute(self.databasePool)
            .await?;
        Ok(())
    }
}

fn convertCollectorRow((userId, publicId, displayName): CollectorRow) -> Collector {
    Collector::new(userId, publicId, displayName)
}

fn convertVisitRow((userId, publicId, name, visitedAt, friend, published): VisitRow) -> VisitRecord {
    VisitRecord::new(Collector::new(userId, publicId, name), visitedAt, (friend, published))
}
