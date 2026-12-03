//! One withdrawal in the privacy erasure ledger
//! (`data/privacy-erasure/<user id>.json`), in the Python API's format:
//! `{"user_id": "<uuid>", "owner_hash": "<sha256 hex of the owner>", "at": <unix seconds>}`.

use chrono::{DateTime, Duration, Utc};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::constant::{LEDGER_KEEP_DAYS, SECONDS_PER_DAY};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ErasureRecord {
    #[serde(rename = "user_id")]
    userId: Uuid,
    #[serde(rename = "owner_hash", default)]
    ownerHash: Option<String>,
    #[serde(rename = "at")]
    erasedAt: f64,
}

impl ErasureRecord {
    pub fn new(userId: Uuid, ownerHash: Option<String>, erasedAt: DateTime<Utc>) -> Self {
        Self { userId, ownerHash, erasedAt: erasedAt.timestamp_micros() as f64 / 1_000_000.0 }
    }

    pub fn getUserId(&self) -> Uuid {
        self.userId
    }

    /// The SHA-256 (hex) of the owner string the member had, if any.
    pub fn getOwnerHash(&self) -> Option<&str> {
        self.ownerHash.as_deref()
    }

    /// Until when the record (and the visitor owner block) is kept.
    pub fn getKeptUntil(&self) -> DateTime<Utc> {
        let erasedAt = DateTime::from_timestamp(self.erasedAt as i64, 0).unwrap_or_default();
        erasedAt + Duration::seconds(LEDGER_KEEP_DAYS * SECONDS_PER_DAY)
    }

    pub fn isExpired(&self, now: DateTime<Utc>) -> bool {
        self.getKeptUntil() < now
    }
}
