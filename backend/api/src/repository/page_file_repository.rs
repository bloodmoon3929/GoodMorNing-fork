//! `page_files`: photos and GLB models attached to notebook pages.

use sqlx::PgPool;
use uuid::Uuid;

pub struct PageFileRepository<'pool> {
    databasePool: &'pool PgPool,
}

impl<'pool> PageFileRepository<'pool> {
    pub fn new(databasePool: &'pool PgPool) -> Self {
        Self { databasePool }
    }

    /// Records an attachment; uploading the same content again is a no-op.
    pub async fn insertPageFile(&self, fileId: &str, ownerId: Uuid, contentType: &str) -> Result<(), sqlx::Error> {
        sqlx::query("INSERT INTO page_files(id, owner_id, mime) VALUES($1, $2, $3) ON CONFLICT (id) DO NOTHING")
            .bind(fileId)
            .bind(ownerId)
            .bind(contentType)
            .execute(self.databasePool)
            .await?;
        Ok(())
    }

    /// The stored content type when `ownerId` owns the attachment.
    pub async fn findOwnedFileType(&self, ownerId: Uuid, fileId: &str) -> Result<Option<String>, sqlx::Error> {
        let row: Option<(String,)> = sqlx::query_as("SELECT mime FROM page_files WHERE id = $1 AND owner_id = $2")
            .bind(fileId)
            .bind(ownerId)
            .fetch_optional(self.databasePool)
            .await?;
        Ok(row.map(|(contentType,)| contentType))
    }
}
