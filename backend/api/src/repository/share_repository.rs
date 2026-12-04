//! `diary_shares`: which diary a member publishes, and its frozen snapshot.
//! Also the checks a snapshot row's picture must pass when it is made.

use serde_json::Value;
use sqlx::PgPool;
use uuid::Uuid;

use crate::constant::{CallerKind, ContentType, PolicyVersion, StickerEngine};
use crate::model::{Collector, DiaryShare, DiarySnapshot};

type ShareRow = (Uuid, Uuid, bool, bool, Value);
type BrowseShareRow = (Uuid, Uuid, String, Uuid, Uuid, Value);

pub struct ShareRepository<'pool> {
    databasePool: &'pool PgPool,
}

impl<'pool> ShareRepository<'pool> {
    pub fn new(databasePool: &'pool PgPool) -> Self {
        Self { databasePool }
    }

    /// The member's published diary: a snapshot shared with friends or on
    /// the radar. At most one exists (publishing one unpublishes the rest).
    pub async fn findActiveShare(&self, ownerId: Uuid) -> Result<Option<DiaryShare>, sqlx::Error> {
        let row: Option<ShareRow> = sqlx::query_as(
            "SELECT s.diary_id, s.revision, s.to_friends, s.on_radar, s.snapshot
             FROM diary_shares s JOIN diaries d ON d.id = s.diary_id
             WHERE d.owner_id = $1 AND s.snapshot IS NOT NULL AND (s.to_friends OR s.on_radar)
             ORDER BY s.updated_at DESC LIMIT 1",
        )
        .bind(ownerId)
        .fetch_optional(self.databasePool)
        .await?;
        Ok(row.and_then(convertShareRow))
    }

    pub async fn findBrowseShare(&self, diaryId: Uuid) -> Result<Option<(Collector, DiaryShare)>, sqlx::Error> {
        let row: Option<BrowseShareRow> = sqlx::query_as(
            "SELECT u.id, u.public_id, COALESCE(u.display_name, ''), s.diary_id, s.browse_revision, s.browse_snapshot
             FROM diary_shares s JOIN diaries d ON d.id = s.diary_id JOIN users u ON u.id = d.owner_id
             WHERE s.diary_id = $1 AND s.on_browse AND s.browse_snapshot IS NOT NULL
             AND u.kind = $2 AND NOT u.deleting AND u.profile_ready
             AND u.terms_version = $3 AND u.privacy_version = $3",
        )
        .bind(diaryId).bind(CallerKind::Member.getStoredText()).bind(PolicyVersion::Current.getText())
        .fetch_optional(self.databasePool).await?;
        Ok(row.and_then(convertBrowseShare))
    }

    pub async fn listBrowseShares(&self, viewerId: Uuid, limit: i64) -> Result<Vec<(Collector, DiaryShare)>, sqlx::Error> {
        let rows: Vec<BrowseShareRow> = sqlx::query_as(
            "SELECT u.id, u.public_id, COALESCE(u.display_name, ''), s.diary_id, s.browse_revision, s.browse_snapshot
             FROM diary_shares s JOIN diaries d ON d.id = s.diary_id JOIN users u ON u.id = d.owner_id
             WHERE s.on_browse AND s.browse_snapshot IS NOT NULL AND u.kind = $2 AND NOT u.deleting AND u.profile_ready
             AND u.terms_version = $3 AND u.privacy_version = $3
             ORDER BY (d.owner_id = $1) DESC, s.browse_updated_at DESC, s.diary_id LIMIT $4",
        )
        .bind(viewerId).bind(CallerKind::Member.getStoredText()).bind(PolicyVersion::Current.getText()).bind(limit)
        .fetch_all(self.databasePool).await?;
        Ok(rows.into_iter().filter_map(convertBrowseShare).collect())
    }

    pub async fn listProfileBooks(&self, ownerId: Uuid) -> Result<Vec<(Uuid, String)>, sqlx::Error> {
        sqlx::query_as(
            "SELECT s.diary_id, COALESCE(s.browse_snapshot ->> 'title', d.title)
             FROM diary_shares s JOIN diaries d ON d.id = s.diary_id
             WHERE d.owner_id = $1 AND s.on_browse AND s.browse_snapshot IS NOT NULL
             ORDER BY s.browse_updated_at DESC, s.diary_id",
        )
        .bind(ownerId).fetch_all(self.databasePool).await
    }

    pub async fn publishBrowse(&self, diaryId: Uuid, snapshot: &DiarySnapshot) -> Result<(), sqlx::Error> {
        sqlx::query(
            "INSERT INTO diary_shares(diary_id, on_browse, browse_snapshot, browse_revision, browse_updated_at)
             VALUES($1, true, $2, gen_random_uuid(), now())
             ON CONFLICT (diary_id) DO UPDATE SET on_browse = true, browse_snapshot = excluded.browse_snapshot,
                 browse_revision = excluded.browse_revision, browse_updated_at = excluded.browse_updated_at",
        )
        .bind(diaryId).bind(sqlx::types::Json(snapshot)).execute(self.databasePool).await?;
        Ok(())
    }

    pub async fn withdrawBrowse(&self, diaryId: Uuid, ownerId: Uuid) -> Result<(), sqlx::Error> {
        sqlx::query(
            "UPDATE diary_shares s SET on_browse = false, browse_snapshot = NULL, browse_revision = NULL,
                 browse_updated_at = NULL
             FROM diaries d WHERE d.id = s.diary_id AND d.id = $1 AND d.owner_id = $2",
        )
        .bind(diaryId).bind(ownerId).execute(self.databasePool).await?;
        Ok(())
    }

    /// Publishes one diary to friends and the radar with a new revision and
    /// takes every other diary of the owner off both (`on_browse` is kept).
    pub async fn publishDiary(&self, ownerId: Uuid, (diaryId, pageNumber): (Uuid, i32), snapshot: &DiarySnapshot) -> Result<Uuid, sqlx::Error> {
        let mut transaction = self.databasePool.begin().await?;
        withdrawShares(&mut transaction, ownerId, Some(diaryId)).await?;
        let (revision,): (Uuid,) = sqlx::query_as(
            "INSERT INTO diary_shares(diary_id, to_friends, on_radar, page_no, snapshot, revision)
             VALUES($1, true, true, $2, $3, gen_random_uuid())
             ON CONFLICT (diary_id) DO UPDATE SET to_friends = true, on_radar = true, page_no = excluded.page_no,
                 snapshot = excluded.snapshot, revision = excluded.revision, updated_at = now()
             RETURNING revision",
        )
        .bind(diaryId).bind(pageNumber).bind(sqlx::types::Json(snapshot))
        .fetch_one(&mut *transaction).await?;
        transaction.commit().await?;
        Ok(revision)
    }

    /// Takes all of the owner's diaries off friends and the radar.
    pub async fn withdrawAll(&self, ownerId: Uuid) -> Result<(), sqlx::Error> {
        let mut transaction = self.databasePool.begin().await?;
        withdrawShares(&mut transaction, ownerId, None).await?;
        transaction.commit().await
    }

    /// `Some(goods title)` when the publisher may show this sticker: their
    /// own (not in the bin) or a sample. `None` when they may not.
    pub async fn findPublishableSticker(&self, ownerId: Uuid, stickerId: &str) -> Result<Option<Option<String>>, sqlx::Error> {
        let row: Option<(Option<String>,)> = sqlx::query_as(
            "SELECT COALESCE(g.snapshot ->> 'title', s.metadata -> 'goods' ->> 'title')
             FROM stickers s LEFT JOIN sticker_goods g ON g.sticker_id = s.id AND g.user_id = $2
             WHERE s.id = $1 AND (s.engine = $3 OR EXISTS(SELECT 1 FROM sticker_ownership o
                 WHERE o.sticker_id = s.id AND o.user_id = $2 AND o.trashed_at IS NULL))",
        )
        .bind(stickerId).bind(ownerId).bind(StickerEngine::Sample.getText())
        .fetch_optional(self.databasePool)
        .await?;
        Ok(row.map(|(goodsTitle,)| goodsTitle))
    }

    /// The publisher's own PNG attachment.
    pub async fn isPublishableAttachment(&self, ownerId: Uuid, fileId: &str) -> Result<bool, sqlx::Error> {
        let found: Option<(i32,)> = sqlx::query_as(
            "SELECT 1 FROM page_files WHERE id = $1 AND owner_id = $2 AND mime = $3",
        )
        .bind(fileId).bind(ownerId).bind(ContentType::Png.getText())
        .fetch_optional(self.databasePool)
        .await?;
        Ok(found.is_some())
    }
}

async fn withdrawShares(transaction: &mut sqlx::Transaction<'_, sqlx::Postgres>, ownerId: Uuid, keptDiary: Option<Uuid>) -> Result<(), sqlx::Error> {
    sqlx::query(
        "UPDATE diary_shares s SET to_friends = false, on_radar = false,
             snapshot = NULL, page_no = NULL, updated_at = now()
         FROM diaries d
         WHERE d.id = s.diary_id AND d.owner_id = $1 AND ($2::uuid IS NULL OR s.diary_id <> $2)
           AND (s.to_friends OR s.on_radar)",
    )
    .bind(ownerId)
    .bind(keptDiary)
    .execute(&mut **transaction)
    .await?;
    Ok(())
}

fn convertShareRow((diaryId, revision, toFriends, onRadar, snapshot): ShareRow) -> Option<DiaryShare> {
    let snapshot: DiarySnapshot = serde_json::from_value(snapshot).ok()?;
    Some(DiaryShare::new(diaryId, revision, (toFriends, onRadar), snapshot))
}

fn convertBrowseShare((userId, publicId, name, diaryId, revision, snapshot): BrowseShareRow) -> Option<(Collector, DiaryShare)> {
    let collector = Collector::new(userId, publicId, name);
    let share = convertShareRow((diaryId, revision, false, false, snapshot))?;
    Some((collector, share))
}
