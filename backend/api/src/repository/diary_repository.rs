use sqlx::PgPool;
use uuid::Uuid;

use crate::constant::DefaultText;
use crate::model::Diary;

type DiaryRow = (Uuid, String, bool, String);

pub struct DiaryRepository<'pool> {
    databasePool: &'pool PgPool,
}

impl<'pool> DiaryRepository<'pool> {
    pub fn new(databasePool: &'pool PgPool) -> Self {
        Self { databasePool }
    }

    /// The collector's first diary, created the first time it is needed.
    pub async fn ensureFirstDiary(&self, ownerId: Uuid) -> Result<Diary, sqlx::Error> {
        sqlx::query(
            "INSERT INTO diaries(owner_id, is_first, title) VALUES($1, true, $2)
             ON CONFLICT (owner_id) WHERE is_first DO NOTHING",
        )
        .bind(ownerId)
        .bind(DefaultText::DiaryTitle.getText())
        .execute(self.databasePool)
        .await?;
        self.readFirstDiary(ownerId).await
    }

    async fn readFirstDiary(&self, ownerId: Uuid) -> Result<Diary, sqlx::Error> {
        let row: DiaryRow = sqlx::query_as(
            "SELECT id, title, is_first, cover_design FROM diaries WHERE owner_id = $1 AND is_first",
        )
        .bind(ownerId)
        .fetch_one(self.databasePool)
        .await?;
        Ok(convertDiaryRow(row))
    }

    /// Every diary, the first one first, then in creation order.
    pub async fn listDiaries(&self, ownerId: Uuid) -> Result<Vec<Diary>, sqlx::Error> {
        let rows: Vec<DiaryRow> = sqlx::query_as(
            "SELECT id, title, is_first, cover_design FROM diaries WHERE owner_id = $1
             ORDER BY is_first DESC, position, created_at",
        )
        .bind(ownerId)
        .fetch_all(self.databasePool)
        .await?;
        Ok(rows.into_iter().map(convertDiaryRow).collect())
    }

    pub async fn findOtherDiary(&self, ownerId: Uuid, diaryId: Uuid) -> Result<Option<Diary>, sqlx::Error> {
        let row: Option<DiaryRow> = sqlx::query_as(
            "SELECT id, title, is_first, cover_design FROM diaries WHERE owner_id = $1 AND id = $2 AND NOT is_first",
        )
        .bind(ownerId)
        .bind(diaryId)
        .fetch_optional(self.databasePool)
        .await?;
        Ok(row.map(convertDiaryRow))
    }

    /// Adds a diary unless the owner already has `diaryLimit`. Serialised per
    /// owner with an advisory lock so two requests cannot both pass the count.
    pub async fn createDiaryWithinLimit(&self, ownerId: Uuid, diaryTitle: &str, diaryLimit: i64) -> Result<Option<Diary>, sqlx::Error> {
        let mut transaction = self.databasePool.begin().await?;
        sqlx::query("SELECT pg_advisory_xact_lock(hashtextextended($1::text, 0))")
            .bind(ownerId).execute(&mut *transaction).await?;
        let (diaryCount,): (i64,) = sqlx::query_as("SELECT count(*) FROM diaries WHERE owner_id = $1")
            .bind(ownerId).fetch_one(&mut *transaction).await?;
        if diaryCount >= diaryLimit {
            return Ok(None);
        }
        let createdDiary = insertDiary(&mut transaction, ownerId, diaryTitle, diaryCount).await?;
        transaction.commit().await?;
        Ok(Some(createdDiary))
    }

    /// Diaries of the very first editor, kept from the legacy import.
    pub async fn listPrototypeDiaries(&self, ownerId: Uuid) -> Result<Vec<serde_json::Value>, sqlx::Error> {
        let rows: Vec<(serde_json::Value,)> = sqlx::query_as(
            "SELECT body FROM prototype_diaries WHERE owner_id = $1 ORDER BY updated_at DESC, id",
        )
        .bind(ownerId)
        .fetch_all(self.databasePool)
        .await?;
        Ok(rows.into_iter().map(|(diaryBody,)| diaryBody).collect())
    }

    pub async fn updateCover(&self, diaryId: Uuid, (diaryTitle, coverDesign): (&str, &str)) -> Result<(), sqlx::Error> {
        sqlx::query("UPDATE diaries SET title = $2, cover_design = $3, updated_at = now() WHERE id = $1")
            .bind(diaryId)
            .bind(diaryTitle)
            .bind(coverDesign)
            .execute(self.databasePool)
            .await?;
        Ok(())
    }
}

async fn insertDiary(transaction: &mut sqlx::Transaction<'_, sqlx::Postgres>, ownerId: Uuid, diaryTitle: &str, position: i64) -> Result<Diary, sqlx::Error> {
    let row: DiaryRow = sqlx::query_as(
        "INSERT INTO diaries(owner_id, title, position) VALUES($1, $2, $3) RETURNING id, title, is_first, cover_design",
    )
    .bind(ownerId)
    .bind(diaryTitle)
    .bind(position as i32)
    .fetch_one(&mut **transaction)
    .await?;
    Ok(convertDiaryRow(row))
}

fn convertDiaryRow((diaryId, diaryTitle, firstDiary, coverDesign): DiaryRow) -> Diary {
    Diary::new(diaryId, diaryTitle, firstDiary).withCoverDesign(coverDesign)
}
