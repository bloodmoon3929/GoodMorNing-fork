//! Emptying the bin: ownership rows past their purge time, then stickers
//! nobody owns any more.

use chrono::{DateTime, Utc};
use sqlx::{PgPool, Postgres, Transaction};

use crate::constant::StickerEngine;

pub struct TrashRepository<'pool> {
    databasePool: &'pool PgPool,
}

impl<'pool> TrashRepository<'pool> {
    pub fn new(databasePool: &'pool PgPool) -> Self {
        Self { databasePool }
    }

    pub async fn purgeOwnedTrash(&self, ownerId: uuid::Uuid, assetId: &str) -> Result<Option<bool>, sqlx::Error> {
        let mut transaction = self.databasePool.begin().await?;
        let removed = deleteOwnedTrash(&mut transaction, ownerId, assetId).await?;
        if !removed {
            return Ok(None);
        }
        sqlx::query("SELECT id FROM stickers WHERE id = $1 FOR UPDATE")
            .bind(assetId).execute(&mut *transaction).await?;
        let orphanIds = deleteOrphanStickers(&mut transaction, &[assetId.to_owned()]).await?;
        transaction.commit().await?;
        Ok(Some(!orphanIds.is_empty()))
    }

    /// Deletes bin entries thrown away before `trashCutoff` (and the goods
    /// links of those owners). Returns the sticker ids that now have no
    /// owner and were deleted too, so their files can be removed.
    pub async fn purgeTrashedBefore(&self, trashCutoff: DateTime<Utc>) -> Result<Vec<String>, sqlx::Error> {
        let mut transaction = self.databasePool.begin().await?;
        let purgedIds = deleteExpiredOwnerships(&mut transaction, trashCutoff).await?;
        let orphanIds = deleteOrphanStickers(&mut transaction, &purgedIds).await?;
        transaction.commit().await?;
        Ok(orphanIds)
    }
}

async fn deleteOwnedTrash(transaction: &mut Transaction<'_, Postgres>, ownerId: uuid::Uuid, assetId: &str) -> Result<bool, sqlx::Error> {
    let removed: Option<(String,)> = sqlx::query_as(
        "WITH purged AS (DELETE FROM sticker_ownership WHERE user_id = $1 AND sticker_id = $2 AND trashed_at IS NOT NULL RETURNING sticker_id),
              unlinked AS (DELETE FROM sticker_goods WHERE user_id = $1 AND sticker_id IN (SELECT sticker_id FROM purged))
         SELECT sticker_id FROM purged",
    )
    .bind(ownerId).bind(assetId)
    .fetch_optional(&mut **transaction).await?;
    Ok(removed.is_some())
}

async fn deleteExpiredOwnerships(transaction: &mut Transaction<'_, Postgres>, trashCutoff: DateTime<Utc>) -> Result<Vec<String>, sqlx::Error> {
    let purgedRows: Vec<(String,)> = sqlx::query_as(
        "WITH purged AS (DELETE FROM sticker_ownership WHERE trashed_at < $1 RETURNING sticker_id, user_id),
              unlinked AS (DELETE FROM sticker_goods g USING purged p
                           WHERE g.sticker_id = p.sticker_id AND g.user_id = p.user_id)
         SELECT DISTINCT sticker_id FROM purged",
    )
    .bind(trashCutoff)
    .fetch_all(&mut **transaction)
    .await?;
    Ok(purgedRows.into_iter().map(|(stickerId,)| stickerId).collect())
}

async fn deleteOrphanStickers(transaction: &mut Transaction<'_, Postgres>, purgedIds: &[String]) -> Result<Vec<String>, sqlx::Error> {
    let orphanRows: Vec<(String,)> = sqlx::query_as(
        "DELETE FROM stickers s WHERE s.id = ANY($1) AND s.engine <> $2
           AND NOT EXISTS (SELECT 1 FROM sticker_ownership o WHERE o.sticker_id = s.id) RETURNING s.id",
    )
    .bind(purgedIds)
    .bind(StickerEngine::Sample.getText())
    .fetch_all(&mut **transaction)
    .await?;
    Ok(orphanRows.into_iter().map(|(stickerId,)| stickerId).collect())
}
