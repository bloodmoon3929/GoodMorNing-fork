//! The `ml_jobs` queue shared with the Python AI worker.

use chrono::{DateTime, Utc};
use serde_json::Value;
use sqlx::PgPool;
use uuid::Uuid;

use crate::constant::{JobKind, JobMessage, JobState, StoredField, WorkerAddress};
use crate::model::MlJob;

type JobRow = (Uuid, String, String, i16, String, Option<String>, DateTime<Utc>);

pub struct JobRepository<'pool> {
    databasePool: &'pool PgPool,
}

impl<'pool> JobRepository<'pool> {
    pub fn new(databasePool: &'pool PgPool) -> Self {
        Self { databasePool }
    }

    pub async fn countQueuedJobs(&self) -> Result<i64, sqlx::Error> {
        let (queuedCount,): (i64,) = sqlx::query_as("SELECT count(*) FROM ml_jobs WHERE state = $1")
            .bind(JobState::Queued.getText())
            .fetch_one(self.databasePool)
            .await?;
        Ok(queuedCount)
    }

    /// Queues a sticker job and wakes the worker (`NOTIFY ml_jobs`) on commit.
    pub async fn enqueueStickerJob(&self, ownerId: Uuid, jobId: Uuid, jobInput: &Value) -> Result<(), sqlx::Error> {
        let mut transaction = self.databasePool.begin().await?;
        sqlx::query("INSERT INTO ml_jobs(id, user_id, kind, state, progress, message, input) VALUES($1, $2, $3, $4, 0, $5, $6)")
            .bind(jobId).bind(ownerId).bind(JobKind::Sticker.getText()).bind(JobState::Queued.getText())
            .bind(JobMessage::Waiting.getText()).bind(jobInput)
            .execute(&mut *transaction).await?;
        sqlx::query("SELECT pg_notify($1, $2)")
            .bind(WorkerAddress::JobChannel.getText()).bind(jobId.to_string())
            .execute(&mut *transaction).await?;
        transaction.commit().await
    }

    /// The collector's latest jobs, newest first.
    pub async fn listRecentJobs(&self, ownerId: Uuid, jobLimit: i64) -> Result<Vec<MlJob>, sqlx::Error> {
        let rows: Vec<JobRow> = sqlx::query_as(
            "SELECT id, COALESCE(input ->> $3, ''), state, progress, message, sticker_id, created_at
             FROM ml_jobs WHERE user_id = $1 ORDER BY created_at DESC, id LIMIT $2",
        )
        .bind(ownerId)
        .bind(jobLimit)
        .bind(StoredField::Name.getText())
        .fetch_all(self.databasePool)
        .await?;
        Ok(rows.into_iter().map(convertJobRow).collect())
    }

    /// At start-up: jobs left `running` by a stopped server become failed.
    pub async fn failInterruptedJobs(&self) -> Result<u64, sqlx::Error> {
        let updated = sqlx::query("UPDATE ml_jobs SET state = $1, progress = 0, message = $2, finished_at = now() WHERE state = $3")
            .bind(JobState::Failed.getText())
            .bind(JobMessage::InterruptedByRestart.getText())
            .bind(JobState::Running.getText())
            .execute(self.databasePool)
            .await?;
        Ok(updated.rows_affected())
    }
}

fn convertJobRow((jobId, jobName, jobState, jobProgress, progressMessage, stickerId, createdAt): JobRow) -> MlJob {
    let mut mlJob = MlJob::new(jobId, jobName, jobState, jobProgress, progressMessage, createdAt);
    mlJob.attachSticker(stickerId);
    mlJob
}
