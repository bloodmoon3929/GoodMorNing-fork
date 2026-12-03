use serde_json::Value;
use sqlx::PgPool;
use uuid::Uuid;

use crate::model::Safe;

type SafeRow = (String, String, String, Value);

pub struct SafeRepository<'pool> {
    databasePool: &'pool PgPool,
}

impl<'pool> SafeRepository<'pool> {
    pub fn new(databasePool: &'pool PgPool) -> Self {
        Self { databasePool }
    }

    pub async fn readSafe(&self, ownerId: Uuid) -> Result<Option<Safe>, sqlx::Error> {
        let row: Option<SafeRow> = sqlx::query_as(
            "SELECT name, color, size, body FROM safes WHERE owner_id = $1",
        )
        .bind(ownerId)
        .fetch_optional(self.databasePool)
        .await?;
        Ok(row.map(|(safeName, doorColor, doorSize, doorDecorations)| {
            Safe::new(safeName, doorColor, doorSize, doorDecorations)
        }))
    }

    pub async fn saveSafe(&self, ownerId: Uuid, safe: &Safe) -> Result<(), sqlx::Error> {
        sqlx::query(
            "INSERT INTO safes(owner_id, name, color, size, body) VALUES($1, $2, $3, $4, $5)
             ON CONFLICT (owner_id) DO UPDATE SET name = excluded.name, color = excluded.color,
                 size = excluded.size, body = excluded.body, updated_at = now()",
        )
        .bind(ownerId)
        .bind(safe.getSafeName())
        .bind(safe.getDoorColor())
        .bind(safe.getDoorSize())
        .bind(safe.getDoorDecorations())
        .execute(self.databasePool)
        .await?;
        Ok(())
    }
}
