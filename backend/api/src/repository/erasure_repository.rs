//! What withdrawal erases: the stickers only this member owns, the folders
//! of their sticker jobs, their notebook files, and finally the user row
//! (foreign keys cascade to everything else they own).

use sqlx::PgPool;
use uuid::Uuid;

use crate::constant::{StickerEngine, StoredField};

pub struct ErasureRepository<'pool> {
    databasePool: &'pool PgPool,
}

impl<'pool> ErasureRepository<'pool> {
    pub fn new(databasePool: &'pool PgPool) -> Self {
        Self { databasePool }
    }

    /// Stickers and photos nobody else owns (samples never).
    pub async fn listSoleStickers(&self, userId: Uuid) -> Result<Vec<String>, sqlx::Error> {
        let rows: Vec<(String,)> = sqlx::query_as(
            "SELECT s.id FROM stickers s JOIN sticker_ownership o ON o.sticker_id = s.id AND o.user_id = $1
             WHERE s.engine <> $2
               AND NOT EXISTS (SELECT 1 FROM sticker_ownership x WHERE x.sticker_id = s.id AND x.user_id <> $1)",
        )
        .bind(userId).bind(StickerEngine::Sample.getText())
        .fetch_all(self.databasePool).await?;
        Ok(rows.into_iter().map(|(stickerId,)| stickerId).collect())
    }

    /// Asset folders of the member's jobs that never became a sticker.
    pub async fn listUnfinishedJobAssets(&self, userId: Uuid) -> Result<Vec<String>, sqlx::Error> {
        let rows: Vec<(Option<String>,)> = sqlx::query_as(
            "SELECT input ->> $2 FROM ml_jobs WHERE user_id = $1 AND sticker_id IS NULL",
        )
        .bind(userId).bind(StoredField::AssetId.getText())
        .fetch_all(self.databasePool).await?;
        Ok(rows.into_iter().filter_map(|(assetId,)| assetId).collect())
    }

    pub async fn listNotebookFiles(&self, userId: Uuid) -> Result<Vec<String>, sqlx::Error> {
        let rows: Vec<(String,)> = sqlx::query_as("SELECT id FROM page_files WHERE owner_id = $1")
            .bind(userId).fetch_all(self.databasePool).await?;
        Ok(rows.into_iter().map(|(fileId,)| fileId).collect())
    }

    /// Deletes the sole stickers and the member (only while marked deleting).
    pub async fn deleteMemberRows(&self, userId: Uuid, soleStickerIds: &[String]) -> Result<(), sqlx::Error> {
        let mut transaction = self.databasePool.begin().await?;
        sqlx::query("DELETE FROM stickers WHERE id = ANY($1) AND engine <> $2")
            .bind(soleStickerIds).bind(StickerEngine::Sample.getText())
            .execute(&mut *transaction).await?;
        sqlx::query("DELETE FROM users WHERE id = $1 AND deleting").bind(userId).execute(&mut *transaction).await?;
        transaction.commit().await
    }
}
