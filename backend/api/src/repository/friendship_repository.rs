//! `friendships` and `messages`. A pair of members has at most one row;
//! `user_a` is always the smaller id.

use chrono::{DateTime, Utc};
use sqlx::PgPool;
use uuid::Uuid;

use crate::constant::{CallerKind, FriendshipStatus, PolicyVersion};
use crate::model::{ChatMessage, Collector, FriendRecord, Friendship};

type FriendshipRow = (Uuid, Uuid, Uuid, Uuid, String);
type FriendRow = (Uuid, Uuid, Uuid, Uuid, String, Uuid, Uuid, String, bool, Option<Uuid>);
type MessageRow = (Uuid, Uuid, String, Option<String>, DateTime<Utc>);

/// The other member must still be a collector (finished profile, current
/// terms, not being deleted).
const FRIENDS_QUERY: &str = "SELECT f.id, f.user_a, f.user_b, f.requested_by, f.status,
        u.id, u.public_id, COALESCE(u.display_name, ''),
        EXISTS(SELECT 1 FROM diaries d JOIN diary_shares s ON s.diary_id = d.id
            WHERE d.owner_id = u.id AND s.snapshot IS NOT NULL AND s.to_friends),
        (SELECT d.id FROM diaries d JOIN diary_shares s ON s.diary_id = d.id
            WHERE d.owner_id = u.id AND s.on_browse AND s.browse_snapshot IS NOT NULL
            ORDER BY s.browse_updated_at DESC, d.id LIMIT 1)
    FROM friendships f JOIN users u ON u.id = CASE WHEN f.user_a = $1 THEN f.user_b ELSE f.user_a END
    WHERE $1 IN (f.user_a, f.user_b) AND f.status <> $2 AND u.kind = $3 AND NOT u.deleting
      AND u.profile_ready AND u.terms_version = $4 AND u.privacy_version = $4
    ORDER BY f.updated_at DESC, f.id";

const ACTIVE_THREAD_QUERY: &str = "SELECT f.id, f.user_a, f.user_b, f.requested_by, f.status
    FROM friendships f JOIN users u ON u.id = CASE WHEN f.user_a = $2 THEN f.user_b ELSE f.user_a END
    WHERE f.id = $1 AND $2 IN (f.user_a, f.user_b) AND f.status = $3 AND u.kind = $4 AND NOT u.deleting
      AND u.profile_ready AND u.terms_version = $5 AND u.privacy_version = $5";

pub struct FriendshipRepository<'pool> {
    databasePool: &'pool PgPool,
}

impl<'pool> FriendshipRepository<'pool> {
    pub fn new(databasePool: &'pool PgPool) -> Self {
        Self { databasePool }
    }

    pub async fn findBetween(&self, firstUser: Uuid, secondUser: Uuid) -> Result<Option<Friendship>, sqlx::Error> {
        let row: Option<FriendshipRow> = sqlx::query_as(
            "SELECT id, user_a, user_b, requested_by, status FROM friendships
             WHERE user_a = least($1::uuid, $2::uuid) AND user_b = greatest($1::uuid, $2::uuid)",
        )
        .bind(firstUser).bind(secondUser)
        .fetch_optional(self.databasePool)
        .await?;
        Ok(row.map(convertFriendshipRow))
    }

    /// Requests (or answers) the member touched within the last day.
    pub async fn countRecentRequests(&self, requesterId: Uuid) -> Result<i64, sqlx::Error> {
        let (requestCount,): (i64,) = sqlx::query_as(
            "SELECT count(*) FROM friendships WHERE requested_by = $1 AND updated_at > now() - interval '1 day'",
        )
        .bind(requesterId)
        .fetch_one(self.databasePool)
        .await?;
        Ok(requestCount)
    }

    pub async fn insertRequest(&self, requesterId: Uuid, otherUser: Uuid) -> Result<(), sqlx::Error> {
        sqlx::query(
            "INSERT INTO friendships(user_a, user_b, requested_by, status)
             VALUES(least($1::uuid, $2::uuid), greatest($1::uuid, $2::uuid), $1, $3)
             ON CONFLICT (user_a, user_b) DO NOTHING",
        )
        .bind(requesterId).bind(otherUser).bind(FriendshipStatus::Pending.getText())
        .execute(self.databasePool)
        .await?;
        Ok(())
    }

    pub async fn listFriends(&self, userId: Uuid) -> Result<Vec<FriendRecord>, sqlx::Error> {
        let rows: Vec<FriendRow> = sqlx::query_as(FRIENDS_QUERY)
            .bind(userId).bind(FriendshipStatus::Closed.getText())
            .bind(CallerKind::Member.getStoredText()).bind(PolicyVersion::Current.getText())
            .fetch_all(self.databasePool)
            .await?;
        Ok(rows.into_iter().map(convertFriendRow).collect())
    }

    /// Accepts a request sent to `userId`, or closes any open friendship
    /// (`accept == false`). False when there was nothing to answer.
    pub async fn answerFriendship(&self, friendshipId: Uuid, userId: Uuid, accept: bool) -> Result<bool, sqlx::Error> {
        let newStatus = [FriendshipStatus::Closed, FriendshipStatus::Accepted][usize::from(accept)];
        let answered: Option<(Uuid,)> = sqlx::query_as(
            "UPDATE friendships SET status = $3, updated_at = now()
             WHERE id = $1 AND $2 IN (user_a, user_b)
               AND ((status = $5 AND requested_by <> $2) OR (NOT $4 AND status <> $6))
             RETURNING id",
        )
        .bind(friendshipId).bind(userId).bind(newStatus.getText()).bind(accept)
        .bind(FriendshipStatus::Pending.getText()).bind(FriendshipStatus::Closed.getText())
        .fetch_optional(self.databasePool)
        .await?;
        Ok(answered.is_some())
    }

    /// An accepted friendship of `userId` whose other member is still a collector.
    pub async fn findActiveThread(&self, friendshipId: Uuid, userId: Uuid) -> Result<Option<Friendship>, sqlx::Error> {
        let row: Option<FriendshipRow> = sqlx::query_as(ACTIVE_THREAD_QUERY)
            .bind(friendshipId).bind(userId).bind(FriendshipStatus::Accepted.getText())
            .bind(CallerKind::Member.getStoredText()).bind(PolicyVersion::Current.getText())
            .fetch_optional(self.databasePool)
            .await?;
        Ok(row.map(convertFriendshipRow))
    }

    /// Where `messageId` sits in the thread, to page before it.
    pub async fn findMessageCursor(&self, friendshipId: Uuid, messageId: Uuid) -> Result<Option<(DateTime<Utc>, Uuid)>, sqlx::Error> {
        sqlx::query_as("SELECT sent_at, id FROM messages WHERE friendship_id = $1 AND id = $2")
            .bind(friendshipId).bind(messageId)
            .fetch_optional(self.databasePool)
            .await
    }

    /// Newest first, `pageSize` rows, older than `cursor` when given.
    pub async fn listMessages(&self, friendshipId: Uuid, cursor: Option<(DateTime<Utc>, Uuid)>, pageSize: i64) -> Result<Vec<ChatMessage>, sqlx::Error> {
        let rows: Vec<MessageRow> = sqlx::query_as(
            "SELECT id, sender_id, body, goods_title, sent_at FROM messages
             WHERE friendship_id = $1 AND ($2::timestamptz IS NULL OR (sent_at, id) < ($2, $3))
             ORDER BY sent_at DESC, id DESC LIMIT $4",
        )
        .bind(friendshipId).bind(cursor.map(|(sentAt, _)| sentAt)).bind(cursor.map(|(_, messageId)| messageId)).bind(pageSize)
        .fetch_all(self.databasePool)
        .await?;
        Ok(rows.into_iter().map(|(messageId, senderId, text, goodsTitle, sentAt)| ChatMessage::new(messageId, senderId, text, goodsTitle, sentAt)).collect())
    }

    /// True when this sender already sent this id in this thread (a retry).
    pub async fn hasSentMessage(&self, messageId: Uuid, friendshipId: Uuid, senderId: Uuid) -> Result<bool, sqlx::Error> {
        let found: Option<(i32,)> = sqlx::query_as("SELECT 1 FROM messages WHERE id = $1 AND friendship_id = $2 AND sender_id = $3")
            .bind(messageId).bind(friendshipId).bind(senderId)
            .fetch_optional(self.databasePool)
            .await?;
        Ok(found.is_some())
    }

    pub async fn countRecentMessages(&self, friendshipId: Uuid, senderId: Uuid) -> Result<i64, sqlx::Error> {
        let (messageCount,): (i64,) = sqlx::query_as(
            "SELECT count(*) FROM messages WHERE friendship_id = $1 AND sender_id = $2 AND sent_at > now() - interval '1 minute'",
        )
        .bind(friendshipId).bind(senderId)
        .fetch_one(self.databasePool)
        .await?;
        Ok(messageCount)
    }

    /// False when the id is already used (by another thread or sender).
    pub async fn insertMessage(&self, (messageId, friendshipId, senderId): (Uuid, Uuid, Uuid), text: &str, goodsTitle: Option<&str>) -> Result<bool, sqlx::Error> {
        let saved: Option<(Uuid,)> = sqlx::query_as(
            "INSERT INTO messages(id, friendship_id, sender_id, body, goods_title) VALUES($1, $2, $3, $4, $5)
             ON CONFLICT (id) DO NOTHING RETURNING id",
        )
        .bind(messageId).bind(friendshipId).bind(senderId).bind(text).bind(goodsTitle)
        .fetch_optional(self.databasePool)
        .await?;
        Ok(saved.is_some())
    }
}

fn convertFriendshipRow((friendshipId, userA, userB, requestedBy, status): FriendshipRow) -> Friendship {
    Friendship::new(friendshipId, (userA, userB), requestedBy, status)
}

fn convertFriendRow(row: FriendRow) -> FriendRecord {
    let (friendshipId, userA, userB, requestedBy, status, userId, publicId, name, published, browseDiary) = row;
    let friendship = Friendship::new(friendshipId, (userA, userB), requestedBy, status);
    FriendRecord::new(Collector::new(userId, publicId, name), friendship, published, browseDiary)
}
