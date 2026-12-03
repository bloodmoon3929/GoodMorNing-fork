use sqlx::PgPool;
use uuid::Uuid;

use crate::constant::{CallerKind, Limit, PolicyVersion};
use crate::model::User;

pub struct UserRepository<'pool> {
    databasePool: &'pool PgPool,
}

impl<'pool> UserRepository<'pool> {
    pub fn new(databasePool: &'pool PgPool) -> Self {
        Self { databasePool }
    }

    /// The visitor row for a signed token's owner string, created on first
    /// use. Returns `None` when that owner already became a member.
    pub async fn findOrCreateVisitor(&self, legacyOwner: &str) -> Result<Option<User>, sqlx::Error> {
        let (userId, storedKind): (Uuid, String) = sqlx::query_as(
            "INSERT INTO users(kind, legacy_owner) VALUES($1, $2)
             ON CONFLICT (legacy_owner) DO UPDATE SET last_seen_at = now()
             RETURNING id, kind",
        )
        .bind(CallerKind::Visitor.getStoredText())
        .bind(legacyOwner)
        .fetch_one(self.databasePool)
        .await?;
        let stillVisitor = storedKind == CallerKind::Visitor.getStoredText();
        Ok(stillVisitor.then(|| User::new(userId, CallerKind::Visitor, false)))
    }

    /// A member whose session is live: not revoked, not expired, used within
    /// the idle window, and not being deleted. Touches `last_seen`.
    pub async fn findMemberBySessionHash(&self, tokenHash: &[u8]) -> Result<Option<User>, sqlx::Error> {
        let member: Option<(Uuid, bool)> = sqlx::query_as(
            "UPDATE sessions s SET last_seen = now() FROM users u
             WHERE s.token_hash = $1 AND u.id = s.user_id AND s.revoked_at IS NULL
               AND s.expires_at > now() AND NOT u.deleting
               AND s.last_seen > now() - make_interval(hours => $2)
             RETURNING u.id, (u.profile_ready AND u.terms_version = $3 AND u.privacy_version = $3)",
        )
        .bind(tokenHash)
        .bind(Limit::SessionIdleHours.getValue() as i32)
        .bind(PolicyVersion::Current.getText())
        .fetch_optional(self.databasePool)
        .await?;
        Ok(member.map(|(userId, ready)| User::new(userId, CallerKind::Member, ready)))
    }

    /// The member behind a live session, without touching it (used to
    /// serialise one member's requests before the handler runs).
    pub async fn findSessionUser(&self, tokenHash: &[u8]) -> Result<Option<Uuid>, sqlx::Error> {
        let row: Option<(Uuid,)> = sqlx::query_as(
            "SELECT user_id FROM sessions WHERE token_hash = $1 AND revoked_at IS NULL AND expires_at > now()",
        )
        .bind(tokenHash)
        .fetch_optional(self.databasePool)
        .await?;
        Ok(row.map(|(userId,)| userId))
    }

    /// Visitors that were promoted or deleted are blocked by owner hash.
    pub async fn isVisitorRetired(&self, ownerHash: &[u8]) -> Result<bool, sqlx::Error> {
        let retired: Option<(i32,)> = sqlx::query_as(
            "SELECT 1 FROM retired_visitors WHERE owner_hash = $1 AND expires_at > now()",
        )
        .bind(ownerHash)
        .fetch_optional(self.databasePool)
        .await?;
        Ok(retired.is_some())
    }
}
