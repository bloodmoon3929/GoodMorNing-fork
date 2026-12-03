use chrono::{DateTime, Utc};
use uuid::Uuid;

/// One sticker-making job handed to the Python AI worker.
#[derive(Clone, Debug)]
pub struct MlJob {
    jobId: Uuid,
    jobName: String,
    jobState: String,
    jobProgress: i16,
    progressMessage: String,
    stickerId: Option<String>,
    createdAt: DateTime<Utc>,
}

impl MlJob {
    pub fn new(jobId: Uuid, jobName: String, jobState: String, jobProgress: i16, progressMessage: String, createdAt: DateTime<Utc>) -> Self {
        Self { jobId, jobName, jobState, jobProgress, progressMessage, stickerId: None, createdAt }
    }

    pub fn getJobId(&self) -> Uuid {
        self.jobId
    }

    pub fn getJobName(&self) -> &str {
        &self.jobName
    }

    pub fn getJobState(&self) -> &str {
        &self.jobState
    }

    pub fn getJobProgress(&self) -> i16 {
        self.jobProgress
    }

    pub fn getProgressMessage(&self) -> &str {
        &self.progressMessage
    }

    pub fn getStickerId(&self) -> Option<&str> {
        self.stickerId.as_deref()
    }

    pub fn getCreatedAt(&self) -> DateTime<Utc> {
        self.createdAt
    }

    /// Set once the worker has stored the finished sticker.
    pub fn attachSticker(&mut self, stickerId: Option<String>) {
        self.stickerId = stickerId;
    }
}
