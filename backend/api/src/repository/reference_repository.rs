//! Checks that files and stickers referenced from a page belong to the
//! collector (or are shared samples) before the page is saved.

use sqlx::PgPool;
use uuid::Uuid;

use crate::constant::StickerEngine;

pub struct ReferenceRepository<'pool> {
    databasePool: &'pool PgPool,
}

impl<'pool> ReferenceRepository<'pool> {
    pub fn new(databasePool: &'pool PgPool) -> Self {
        Self { databasePool }
    }

    pub async fn isAttachmentOwned(&self, ownerId: Uuid, attachmentId: &str) -> Result<bool, sqlx::Error> {
        let found: Option<(i32,)> = sqlx::query_as(
            "SELECT 1 FROM page_files WHERE id = $1 AND owner_id = $2",
        )
        .bind(attachmentId)
        .bind(ownerId)
        .fetch_optional(self.databasePool)
        .await?;
        Ok(found.is_some())
    }

    /// Owned (even if in the bin, as the Python API allowed) or a sample.
    pub async fn isStickerAvailable(&self, ownerId: Uuid, stickerId: &str) -> Result<bool, sqlx::Error> {
        let found: Option<(i32,)> = sqlx::query_as(
            "SELECT 1 FROM stickers s WHERE s.id = $1 AND (s.engine = $3 OR EXISTS(
                 SELECT 1 FROM sticker_ownership o WHERE o.sticker_id = s.id AND o.user_id = $2))",
        )
        .bind(stickerId)
        .bind(ownerId)
        .bind(StickerEngine::Sample.getText())
        .fetch_optional(self.databasePool)
        .await?;
        Ok(found.is_some())
    }
}
