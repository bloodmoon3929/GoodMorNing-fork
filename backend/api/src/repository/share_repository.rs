//! `diary_shares`: which diary a member publishes, and its frozen snapshot.
//! Also the checks a snapshot row's picture must pass when it is made.

use serde_json::Value;
use sqlx::PgPool;
use uuid::Uuid;

use crate::constant::{ContentType, StickerEngine};
use crate::model::{DiaryShare, DiarySnapshot};

type ShareRow = (Uuid, Uuid, bool, bool, Value);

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
             snapshot = CASE WHEN s.on_browse THEN s.snapshot END,
             page_no = CASE WHEN s.on_browse THEN s.page_no END, updated_at = now()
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
