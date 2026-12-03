//! Accounts in PostgreSQL: login attempts, social identities, sessions,
//! profiles, withdrawal marks and the periodic clean-up.

use sha2::{Digest, Sha256};
use sqlx::{PgPool, Postgres, Transaction};
use uuid::Uuid;

use crate::constant::{AccountLimit, AccountText, CallerKind, JobState, PolicyVersion, SearchState};
use crate::model::{LoginAttempt, MemberProfile};

type ProfileRow = (Uuid, Option<String>, bool, bool, bool, Option<String>, Option<String>);

/// How finishing a social identity went.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum IdentityOutcome {
    /// The member is being withdrawn; no session was made.
    Deleting,
    /// A session was stored for this member; `true` when a visitor became it.
    SignedIn(Uuid, bool),
}

pub struct AccountRepository<'pool> {
    databasePool: &'pool PgPool,
}

impl<'pool> AccountRepository<'pool> {
    pub fn new(databasePool: &'pool PgPool) -> Self {
        Self { databasePool }
    }

    /// Stores the attempt unless this client already has 30 live ones
    /// (`false`). Attempts of one client are counted under a lock.
    pub async fn recordLoginAttempt(&self, loginAttempt: &LoginAttempt) -> Result<bool, sqlx::Error> {
        let mut transaction = self.databasePool.begin().await?;
        let lockKey = format!("{}{}", AccountText::LoginLockPrefix.getText(), hex::encode(loginAttempt.getClientHash()));
        lockAdvisory(&mut transaction, &lockKey).await?;
        sqlx::query("DELETE FROM oauth_attempts WHERE expires_at < now()").execute(&mut *transaction).await?;
        let (liveCount,): (i64,) = sqlx::query_as("SELECT count(*) FROM oauth_attempts WHERE client_hash = $1")
            .bind(loginAttempt.getClientHash()).fetch_one(&mut *transaction).await?;
        if liveCount >= AccountLimit::AttemptsPerClient.getValue() {
            return Ok(false);
        }
        insertLoginAttempt(&mut transaction, loginAttempt).await?;
        transaction.commit().await?;
        Ok(true)
    }

    /// Consumes a live attempt once. `Some(visitor)` when it existed.
    pub async fn consumeLoginAttempt(&self, loginAttempt: &LoginAttempt) -> Result<Option<Option<Uuid>>, sqlx::Error> {
        let consumed: Option<(Option<Uuid>,)> = sqlx::query_as(
            "UPDATE oauth_attempts SET consumed_at = now()
             WHERE state_hash = $1 AND verifier_hash = $2 AND provider = $3 AND origin = $4 AND config_hash = $5
               AND consumed_at IS NULL AND expires_at > now()
             RETURNING visitor_id",
        )
        .bind(loginAttempt.getStateHash()).bind(loginAttempt.getVerifierHash()).bind(loginAttempt.getProvider().getText())
        .bind(loginAttempt.getOrigin()).bind(loginAttempt.getConfigHash())
        .fetch_optional(self.databasePool).await?;
        Ok(consumed.map(|(visitorId,)| visitorId))
    }

    pub async fn findIdentityUser(&self, provider: &str, subject: &str) -> Result<Option<Uuid>, sqlx::Error> {
        let identity: Option<(Uuid,)> = sqlx::query_as("SELECT user_id FROM auth_identities WHERE provider = $1 AND subject = $2")
            .bind(provider).bind(subject).fetch_optional(self.databasePool).await?;
        Ok(identity.map(|(userId,)| userId))
    }

    /// Signs the identity in, creating its member first when needed: the
    /// `visitorId` row itself becomes the member when it is still a live
    /// visitor (its collection stays), else a new member is made.
    pub async fn completeIdentity(&self, provider: &str, subject: &str, visitorId: Option<Uuid>, sessionHash: &[u8]) -> Result<IdentityOutcome, sqlx::Error> {
        let mut transaction = self.databasePool.begin().await?;
        lockAdvisory(&mut transaction, &format!("{provider}{}{subject}", AccountText::IdentityLockSeparator.getText())).await?;
        let existingUser = findIdentityInTransaction(&mut transaction, provider, subject).await?;
        if let Some((_, true)) = existingUser {
            return Ok(IdentityOutcome::Deleting);
        }
        let (userId, promoted) = match existingUser {
            Some((userId, _)) => (userId, false),
            None => createMember(&mut transaction, provider, subject, visitorId).await?,
        };
        insertSession(&mut transaction, userId, sessionHash).await?;
        transaction.commit().await?;
        Ok(IdentityOutcome::SignedIn(userId, promoted))
    }

    /// Name, flags, avatar presence, provider and legacy owner of a member.
    pub async fn loadMemberProfile(&self, userId: Uuid) -> Result<Option<MemberProfile>, sqlx::Error> {
        let row: Option<ProfileRow> = sqlx::query_as(
            "SELECT u.id, u.display_name, u.profile_ready,
                    (u.terms_version IS NOT DISTINCT FROM $2 AND u.privacy_version IS NOT DISTINCT FROM $2),
                    u.avatar IS NOT NULL,
                    (SELECT provider FROM auth_identities i WHERE i.user_id = u.id ORDER BY i.created_at, i.provider LIMIT 1),
                    u.legacy_owner
             FROM users u WHERE u.id = $1 AND u.kind = $3",
        )
        .bind(userId).bind(PolicyVersion::Current.getText()).bind(CallerKind::Member.getStoredText())
        .fetch_optional(self.databasePool).await?;
        Ok(row.map(convertProfileRow))
    }

    /// `POST /auth/profile`: name, ready, current policy (agreement time
    /// renewed only when the version changes) and optionally the avatar.
    pub async fn saveProfile(&self, userId: Uuid, displayName: &str, avatarChange: Option<Option<Vec<u8>>>) -> Result<(), sqlx::Error> {
        sqlx::query(
            "UPDATE users SET display_name = $2, profile_ready = true,
                avatar = CASE WHEN $3 THEN $4 ELSE avatar END,
                agreed_at = CASE WHEN terms_version IS DISTINCT FROM $5 OR privacy_version IS DISTINCT FROM $5
                                 THEN now() ELSE COALESCE(agreed_at, now()) END,
                terms_version = $5, privacy_version = $5
             WHERE id = $1 AND NOT deleting",
        )
        .bind(userId).bind(displayName).bind(avatarChange.is_some()).bind(avatarChange.flatten())
        .bind(PolicyVersion::Current.getText())
        .execute(self.databasePool).await?;
        Ok(())
    }

    /// The profile given at signup; an already finished profile (a parallel
    /// signup) is never overwritten.
    pub async fn saveFirstProfile(&self, userId: Uuid, displayName: &str, avatar: Option<Vec<u8>>) -> Result<(), sqlx::Error> {
        sqlx::query(
            "UPDATE users SET display_name = $2, avatar = $3, profile_ready = true,
                terms_version = $4, privacy_version = $4, agreed_at = now()
             WHERE id = $1 AND NOT profile_ready AND NOT deleting",
        )
        .bind(userId).bind(displayName).bind(avatar).bind(PolicyVersion::Current.getText())
        .execute(self.databasePool).await?;
        Ok(())
    }

    pub async fn readAvatar(&self, userId: Uuid) -> Result<Option<Vec<u8>>, sqlx::Error> {
        let row: Option<(Option<Vec<u8>>,)> = sqlx::query_as("SELECT avatar FROM users WHERE id = $1")
            .bind(userId).fetch_optional(self.databasePool).await?;
        Ok(row.and_then(|(avatar,)| avatar))
    }

    pub async fn revokeSession(&self, sessionHash: &[u8]) -> Result<(), sqlx::Error> {
        sqlx::query("UPDATE sessions SET revoked_at = now() WHERE token_hash = $1 AND revoked_at IS NULL")
            .bind(sessionHash).execute(self.databasePool).await?;
        Ok(())
    }

    /// Queued or running sticker jobs, or a running photo search.
    pub async fn hasActiveWork(&self, userId: Uuid) -> Result<bool, sqlx::Error> {
        let (activeWork,): (bool,) = sqlx::query_as(
            "SELECT EXISTS(SELECT 1 FROM ml_jobs WHERE user_id = $1 AND state IN ($2, $3))
                 OR EXISTS(SELECT 1 FROM goods_searches WHERE user_id = $1 AND state = $4)",
        )
        .bind(userId).bind(JobState::Queued.getText()).bind(JobState::Running.getText()).bind(SearchState::Running.getText())
        .fetch_one(self.databasePool).await?;
        Ok(activeWork)
    }

    /// Blocks the member at once: deleting flag, no avatar or name, no
    /// sessions, and the visitor owner it grew from retired for 31 days.
    /// Returns the hashes of the sessions that were removed.
    pub async fn markDeleting(&self, userId: Uuid, retiredOwnerHash: Option<Vec<u8>>) -> Result<Vec<Vec<u8>>, sqlx::Error> {
        let mut transaction = self.databasePool.begin().await?;
        sqlx::query("UPDATE users SET deleting = true, avatar = NULL, display_name = $2, deletion_requested_at = COALESCE(deletion_requested_at, now()) WHERE id = $1")
            .bind(userId).bind(AccountText::DeletingName.getText()).execute(&mut *transaction).await?;
        let sessionRows: Vec<(Vec<u8>,)> = sqlx::query_as("DELETE FROM sessions WHERE user_id = $1 RETURNING token_hash")
            .bind(userId).fetch_all(&mut *transaction).await?;
        if let Some(ownerHash) = retiredOwnerHash {
            retireOwner(&mut transaction, &ownerHash).await?;
        }
        transaction.commit().await?;
        Ok(sessionRows.into_iter().map(|(tokenHash,)| tokenHash).collect())
    }

    /// Members whose erasure has not finished yet (retried by maintenance).
    pub async fn listDeletingMembers(&self) -> Result<Vec<Uuid>, sqlx::Error> {
        let rows: Vec<(Uuid,)> = sqlx::query_as("SELECT id FROM users WHERE deleting ORDER BY deletion_requested_at")
            .fetch_all(self.databasePool).await?;
        Ok(rows.into_iter().map(|(userId,)| userId).collect())
    }

    /// Expired attempts, sessions expired or revoked over a day ago, and
    /// expired visitor blocks.
    pub async fn purgeExpiredRecords(&self) -> Result<(), sqlx::Error> {
        sqlx::query("DELETE FROM oauth_attempts WHERE expires_at < now()").execute(self.databasePool).await?;
        sqlx::query("DELETE FROM sessions WHERE expires_at < now() OR revoked_at < now() - make_interval(days => $1)")
            .bind(AccountLimit::RevokedSessionDays.getValue() as i32).execute(self.databasePool).await?;
        sqlx::query("DELETE FROM retired_visitors WHERE expires_at < now()").execute(self.databasePool).await?;
        Ok(())
    }
}

async fn lockAdvisory(transaction: &mut Transaction<'_, Postgres>, lockKey: &str) -> Result<(), sqlx::Error> {
    sqlx::query("SELECT pg_advisory_xact_lock(hashtextextended($1, 0))").bind(lockKey).execute(&mut **transaction).await?;
    Ok(())
}

async fn insertLoginAttempt(transaction: &mut Transaction<'_, Postgres>, loginAttempt: &LoginAttempt) -> Result<(), sqlx::Error> {
    sqlx::query(
        "INSERT INTO oauth_attempts(state_hash, verifier_hash, provider, client_hash, config_hash, origin, visitor_id, policy_version, expires_at)
         VALUES($1, $2, $3, $4, $5, $6, $7, $8, now() + make_interval(mins => $9))",
    )
    .bind(loginAttempt.getStateHash()).bind(loginAttempt.getVerifierHash()).bind(loginAttempt.getProvider().getText())
    .bind(loginAttempt.getClientHash()).bind(loginAttempt.getConfigHash()).bind(loginAttempt.getOrigin())
    .bind(loginAttempt.getVisitorId()).bind(PolicyVersion::Current.getText()).bind(AccountLimit::AttemptMinutes.getValue() as i32)
    .execute(&mut **transaction).await?;
    Ok(())
}

/// The member of an identity and whether it is being withdrawn.
async fn findIdentityInTransaction(transaction: &mut Transaction<'_, Postgres>, provider: &str, subject: &str) -> Result<Option<(Uuid, bool)>, sqlx::Error> {
    sqlx::query_as(
        "SELECT u.id, u.deleting FROM auth_identities i JOIN users u ON u.id = i.user_id WHERE i.provider = $1 AND i.subject = $2",
    )
    .bind(provider).bind(subject).fetch_optional(&mut **transaction).await
}

/// Promotes the visitor when possible, else creates a member; then links
/// the identity. Returns the member and whether a visitor was promoted.
async fn createMember(transaction: &mut Transaction<'_, Postgres>, provider: &str, subject: &str, visitorId: Option<Uuid>) -> Result<(Uuid, bool), sqlx::Error> {
    let promotedUser = match visitorId {
        Some(visitorId) => promoteVisitor(transaction, visitorId).await?,
        None => None,
    };
    let userId = match promotedUser {
        Some(userId) => userId,
        None => insertMember(transaction).await?,
    };
    sqlx::query("INSERT INTO auth_identities(provider, subject, user_id) VALUES($1, $2, $3)")
        .bind(provider).bind(subject).bind(userId).execute(&mut **transaction).await?;
    Ok((userId, promotedUser.is_some()))
}

/// Turns a live visitor row into a member and blocks its old token.
async fn promoteVisitor(transaction: &mut Transaction<'_, Postgres>, visitorId: Uuid) -> Result<Option<Uuid>, sqlx::Error> {
    let legacyOwner = match lockVisitorOwner(transaction, visitorId).await? {
        Some(legacyOwner) => legacyOwner,
        None => return Ok(None),
    };
    let ownerHash = Sha256::digest(legacyOwner.as_bytes()).to_vec();
    if isOwnerRetired(transaction, &ownerHash).await? {
        return Ok(None);
    }
    sqlx::query("UPDATE users SET kind = $2, display_name = $3 WHERE id = $1")
        .bind(visitorId).bind(CallerKind::Member.getStoredText()).bind(AccountText::NewMemberName.getText())
        .execute(&mut **transaction).await?;
    retireOwner(transaction, &ownerHash).await?;
    Ok(Some(visitorId))
}

/// The owner string of a live visitor row, locked for promotion.
async fn lockVisitorOwner(transaction: &mut Transaction<'_, Postgres>, visitorId: Uuid) -> Result<Option<String>, sqlx::Error> {
    let visitor: Option<(Option<String>,)> = sqlx::query_as(
        "SELECT legacy_owner FROM users WHERE id = $1 AND kind = $2 AND NOT deleting FOR UPDATE",
    )
    .bind(visitorId).bind(CallerKind::Visitor.getStoredText()).fetch_optional(&mut **transaction).await?;
    Ok(visitor.and_then(|(legacyOwner,)| legacyOwner))
}

async fn isOwnerRetired(transaction: &mut Transaction<'_, Postgres>, ownerHash: &[u8]) -> Result<bool, sqlx::Error> {
    let retired: Option<(i32,)> = sqlx::query_as("SELECT 1 FROM retired_visitors WHERE owner_hash = $1 AND expires_at > now()")
        .bind(ownerHash).fetch_optional(&mut **transaction).await?;
    Ok(retired.is_some())
}

async fn insertMember(transaction: &mut Transaction<'_, Postgres>) -> Result<Uuid, sqlx::Error> {
    let (userId,): (Uuid,) = sqlx::query_as("INSERT INTO users(kind, display_name) VALUES($1, $2) RETURNING id")
        .bind(CallerKind::Member.getStoredText()).bind(AccountText::NewMemberName.getText())
        .fetch_one(&mut **transaction).await?;
    Ok(userId)
}

/// A fresh 7-day session; old sessions are tidied first (as Python did).
async fn insertSession(transaction: &mut Transaction<'_, Postgres>, userId: Uuid, sessionHash: &[u8]) -> Result<(), sqlx::Error> {
    sqlx::query("DELETE FROM sessions WHERE expires_at < now() OR revoked_at < now() - make_interval(days => $1)")
        .bind(AccountLimit::RevokedSessionDays.getValue() as i32).execute(&mut **transaction).await?;
    sqlx::query("INSERT INTO sessions(token_hash, user_id, expires_at) VALUES($1, $2, now() + make_interval(days => $3))")
        .bind(sessionHash).bind(userId).bind(AccountLimit::SessionDays.getValue() as i32)
        .execute(&mut **transaction).await?;
    Ok(())
}

/// Blocks a visitor owner (by hash) for 31 days.
async fn retireOwner(transaction: &mut Transaction<'_, Postgres>, ownerHash: &[u8]) -> Result<(), sqlx::Error> {
    sqlx::query(
        "INSERT INTO retired_visitors(owner_hash, expires_at) VALUES($1, now() + make_interval(days => $2))
         ON CONFLICT (owner_hash) DO UPDATE SET expires_at = GREATEST(retired_visitors.expires_at, excluded.expires_at)",
    )
    .bind(ownerHash).bind(AccountLimit::RetiredVisitorDays.getValue() as i32)
    .execute(&mut **transaction).await?;
    Ok(())
}

fn convertProfileRow((userId, displayName, profileCreated, policyAccepted, hasAvatar, provider, legacyOwner): ProfileRow) -> MemberProfile {
    let mut memberProfile = MemberProfile::new(userId, displayName.unwrap_or_default(), profileCreated, policyAccepted, hasAvatar);
    memberProfile.linkProvider(provider);
    memberProfile.linkLegacyOwner(legacyOwner);
    memberProfile
}
