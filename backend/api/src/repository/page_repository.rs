use serde_json::{Value, json};
use sqlx::PgPool;
use uuid::Uuid;

use crate::constant::PageField;

pub struct PageRepository<'pool> {
    databasePool: &'pool PgPool,
}

impl<'pool> PageRepository<'pool> {
    pub fn new(databasePool: &'pool PgPool) -> Self {
        Self { databasePool }
    }

    pub async fn listPageNumbers(&self, diaryId: Uuid) -> Result<Vec<i32>, sqlx::Error> {
        let rows: Vec<(i32,)> = sqlx::query_as(
            "SELECT page_no FROM diary_pages WHERE diary_id = $1 ORDER BY page_no",
        )
        .bind(diaryId)
        .fetch_all(self.databasePool)
        .await?;
        Ok(rows.into_iter().map(|(pageNumber,)| pageNumber).collect())
    }

    pub async fn listPageBodies(&self, diaryId: Uuid) -> Result<Vec<(i32, Value)>, sqlx::Error> {
        sqlx::query_as("SELECT page_no, body FROM diary_pages WHERE diary_id = $1 ORDER BY page_no")
            .bind(diaryId).fetch_all(self.databasePool).await
    }

    pub async fn readPageBody(&self, diaryId: Uuid, pageNumber: i32) -> Result<Option<Value>, sqlx::Error> {
        let row: Option<(Value,)> = sqlx::query_as(
            "SELECT body FROM diary_pages WHERE diary_id = $1 AND page_no = $2",
        )
        .bind(diaryId)
        .bind(pageNumber)
        .fetch_optional(self.databasePool)
        .await?;
        Ok(row.map(|(pageBody,)| pageBody))
    }

    pub async fn savePageBody(&self, diaryId: Uuid, pageNumber: i32, pageBody: &Value) -> Result<(), sqlx::Error> {
        sqlx::query(
            "INSERT INTO diary_pages(diary_id, page_no, body) VALUES($1, $2, $3)
             ON CONFLICT (diary_id, page_no) DO UPDATE SET body = excluded.body, updated_at = now()",
        )
        .bind(diaryId)
        .bind(pageNumber)
        .bind(pageBody)
        .execute(self.databasePool)
        .await?;
        Ok(())
    }

    /// Adds the page after the last one (page 1 always counts as present) and
    /// returns its number, or `None` past `pageLimit`.
    pub async fn appendEmptyPage(&self, diaryId: Uuid, pageLimit: i32) -> Result<Option<i32>, sqlx::Error> {
        let mut transaction = self.databasePool.begin().await?;
        let lastPage = lockAndReadLastPage(&mut transaction, diaryId).await?;
        if lastPage >= pageLimit {
            return Ok(None);
        }
        sqlx::query("INSERT INTO diary_pages(diary_id, page_no, body) VALUES($1, $2, $3)")
            .bind(diaryId).bind(lastPage + 1).bind(makeEmptyPageBody())
            .execute(&mut *transaction).await?;
        transaction.commit().await?;
        Ok(Some(lastPage + 1))
    }
}

/// Locks the diary row so concurrent appends get consecutive numbers.
async fn lockAndReadLastPage(transaction: &mut sqlx::Transaction<'_, sqlx::Postgres>, diaryId: Uuid) -> Result<i32, sqlx::Error> {
    sqlx::query("SELECT 1 FROM diaries WHERE id = $1 FOR UPDATE")
        .bind(diaryId).execute(&mut **transaction).await?;
    let (lastPage,): (i32,) = sqlx::query_as(
        "SELECT COALESCE(max(page_no), 1) FROM diary_pages WHERE diary_id = $1",
    )
    .bind(diaryId).fetch_one(&mut **transaction).await?;
    Ok(lastPage)
}

pub fn makeEmptyPageBody() -> Value {
    json!({ PageField::Stickers.getText(): [], PageField::Photos.getText(): [] })
}
