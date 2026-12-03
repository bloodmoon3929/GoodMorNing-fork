//! Writing imported rows into the v2 database, all inside one transaction
//! that is committed only after the counts match (or rolled back for a dry
//! run). Rows travel as JSON arrays (`jsonb_array_elements`), copied tables
//! as JSON records in v2 column names (`jsonb_populate_recordset`).

use chrono::{DateTime, Utc};
use serde::Serialize;
use serde_json::Value;
use sqlx::{PgPool, Postgres, Transaction};
use uuid::Uuid;

use crate::constant::{ImportLimit, StickerEngine};

pub type UserImportRow = (
    Uuid, &'static str, String, Option<String>, Uuid, bool, Option<String>, Option<String>, Option<String>,
    Option<DateTime<Utc>>, bool, Option<DateTime<Utc>>, DateTime<Utc>,
);
pub type IdentityImportRow = (String, String, Uuid, DateTime<Utc>);
pub type SessionImportRow = (String, Uuid, DateTime<Utc>, DateTime<Utc>, DateTime<Utc>);
pub type RetiredImportRow = (String, DateTime<Utc>);
pub type StickerImportRow = (String, String, String, String, Uuid, Value, DateTime<Utc>);
pub type OwnershipImportRow = (String, Uuid, DateTime<Utc>, Option<DateTime<Utc>>);
pub type StickerGoodsImportRow = (String, Uuid, Option<Uuid>, Option<String>, String, Value, DateTime<Utc>);
pub type DiaryImportRow = (Uuid, Uuid, bool, String, i32, DateTime<Utc>, DateTime<Utc>);
pub type PageImportRow = (Uuid, i32, Value, DateTime<Utc>);
pub type SafeImportRow = (Uuid, String, String, String, Value, DateTime<Utc>);
pub type PageFileImportRow = (String, Uuid, String);
pub type PrototypeImportRow = (String, Uuid, Value, DateTime<Utc>);
pub type ShareImportRow = (Uuid, i32, Value, Uuid, DateTime<Utc>);
pub type FriendshipImportRow = (Uuid, Uuid, Uuid, Uuid, String, DateTime<Utc>);
pub type MessageImportRow = (Uuid, Uuid, Uuid, String, Option<String>, DateTime<Utc>);
pub type GuestbookImportRow = (Uuid, Uuid, String, DateTime<Utc>);
pub type VisitImportRow = (Uuid, Uuid, DateTime<Utc>);
pub type BarcodeImportRow = (String, Uuid);
pub type CatalogAdminImportRow = (Uuid,);

/// Every v2 table the import writes, in a safe insertion order.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum TargetTable {
    Users,
    AuthIdentities,
    Sessions,
    RetiredVisitors,
    Products,
    ProductBarcodes,
    ProductLinks,
    ProductHistory,
    CatalogAdmins,
    CatalogMalls,
    CatalogOffers,
    CatalogOfferHistory,
    CatalogCollectJobs,
    CatalogRawListings,
    CatalogQueryCache,
    CatalogQueryOffers,
    CatalogImages,
    CatalogEmbeddings,
    Stickers,
    StickerOwnership,
    StickerGoods,
    Diaries,
    DiaryPages,
    Safes,
    PageFiles,
    PrototypeDiaries,
    DiaryShares,
    Friendships,
    Messages,
    Guestbook,
    DiaryVisits,
}

/// Table names in the same order as the variants above.
const TABLE_NAMES: [&str; 31] = [
    "users", "auth_identities", "sessions", "retired_visitors", "products", "product_barcodes", "product_links",
    "product_history", "catalog_admins", "catalog_malls", "catalog_offers", "catalog_offer_history",
    "catalog_collect_jobs", "catalog_raw_listings", "catalog_query_cache", "catalog_query_offers", "catalog_images",
    "catalog_embeddings", "stickers", "sticker_ownership", "sticker_goods", "diaries", "diary_pages", "safes",
    "page_files", "prototype_diaries", "diary_shares", "friendships", "messages", "guestbook", "diary_visits",
];

/// INSERT statements in the same order as the variants above. Rows are
/// JSON arrays (`r->>N`) or, for copied tables, JSON records.
const INSERT_STATEMENTS: [&str; 31] = [
    // Users
    "INSERT INTO users(id, kind, legacy_owner, display_name, public_id, profile_ready, terms_version,
                    privacy_version, avatar, agreed_at, deleting, deletion_requested_at, created_at)
                SELECT (r->>0)::uuid, r->>1, r->>2, r->>3, (r->>4)::uuid, (r->>5)::boolean, r->>6, r->>7, decode(r->>8, 'hex'),
                    (r->>9)::timestamptz, (r->>10)::boolean, (r->>11)::timestamptz, (r->>12)::timestamptz
                FROM jsonb_array_elements($1) r",
    // AuthIdentities
    "INSERT INTO auth_identities(provider, subject, user_id, created_at)
                SELECT r->>0, r->>1, (r->>2)::uuid, (r->>3)::timestamptz FROM jsonb_array_elements($1) r",
    // Sessions
    "INSERT INTO sessions(token_hash, user_id, created_at, expires_at, last_seen)
                SELECT decode(r->>0, 'hex'), (r->>1)::uuid, (r->>2)::timestamptz, (r->>3)::timestamptz, (r->>4)::timestamptz
                FROM jsonb_array_elements($1) r",
    // RetiredVisitors
    "INSERT INTO retired_visitors(owner_hash, expires_at)
                SELECT decode(r->>0, 'hex'), (r->>1)::timestamptz FROM jsonb_array_elements($1) r",
    // Products
    "INSERT INTO products(id, title, brand, description, status, source, version, created_at, updated_at)
                SELECT id, title, brand, description, status, source, version, created_at, updated_at
                FROM jsonb_populate_recordset(NULL::products, $1)",
    // ProductBarcodes
    "INSERT INTO product_barcodes(gtin, product_id)
                SELECT r->>0, (r->>1)::uuid FROM jsonb_array_elements($1) r",
    // ProductLinks
    "INSERT INTO product_links(product_id, url, label, affiliate, created_at)
                SELECT product_id, url, label, affiliate, created_at FROM jsonb_populate_recordset(NULL::product_links, $1)",
    // ProductHistory
    "INSERT INTO product_history(product_id, action, snapshot, created_at)
                SELECT product_id, action, snapshot, created_at FROM jsonb_populate_recordset(NULL::product_history, $1)",
    // CatalogAdmins
    "INSERT INTO catalog_admins(user_id) SELECT (r->>0)::uuid FROM jsonb_array_elements($1) r",
    // CatalogMalls
    "INSERT INTO catalog_malls SELECT * FROM jsonb_populate_recordset(NULL::catalog_malls, $1)",
    // CatalogOffers
    "INSERT INTO catalog_offers SELECT * FROM jsonb_populate_recordset(NULL::catalog_offers, $1)",
    // CatalogOfferHistory
    "INSERT INTO catalog_offer_history(offer_id, price, shipping_fee, availability, observed_at)
                SELECT offer_id, price, shipping_fee, availability, observed_at FROM jsonb_populate_recordset(NULL::catalog_offer_history, $1)",
    // CatalogCollectJobs
    "INSERT INTO catalog_collect_jobs SELECT * FROM jsonb_populate_recordset(NULL::catalog_collect_jobs, $1)",
    // CatalogRawListings
    "INSERT INTO catalog_raw_listings(job_id, offer_id, payload, match_state, collected_at)
                SELECT job_id, offer_id, payload, match_state, collected_at FROM jsonb_populate_recordset(NULL::catalog_raw_listings, $1)",
    // CatalogQueryCache
    "INSERT INTO catalog_query_cache SELECT * FROM jsonb_populate_recordset(NULL::catalog_query_cache, $1)",
    // CatalogQueryOffers
    "INSERT INTO catalog_query_offers SELECT * FROM jsonb_populate_recordset(NULL::catalog_query_offers, $1)",
    // CatalogImages
    "INSERT INTO catalog_images SELECT * FROM jsonb_populate_recordset(NULL::catalog_images, $1)",
    // CatalogEmbeddings
    "INSERT INTO catalog_embeddings SELECT * FROM jsonb_populate_recordset(NULL::catalog_embeddings, $1)",
    // Stickers
    "INSERT INTO stickers(id, kind, name, engine, creator_id, metadata, created_at)
                SELECT r->>0, r->>1, r->>2, r->>3, (r->>4)::uuid, r->5, (r->>6)::timestamptz FROM jsonb_array_elements($1) r",
    // StickerOwnership
    "INSERT INTO sticker_ownership(sticker_id, user_id, origin, acquired_at, trashed_at)
                SELECT r->>0, (r->>1)::uuid, 'created', (r->>2)::timestamptz, (r->>3)::timestamptz FROM jsonb_array_elements($1) r",
    // StickerGoods
    "INSERT INTO sticker_goods(sticker_id, user_id, product_id, gtin, match_method, snapshot, confirmed_at)
                SELECT r->>0, (r->>1)::uuid, (r->>2)::uuid, r->>3, r->>4, r->5, (r->>6)::timestamptz FROM jsonb_array_elements($1) r",
    // Diaries
    "INSERT INTO diaries(id, owner_id, is_first, title, position, created_at, updated_at)
                SELECT (r->>0)::uuid, (r->>1)::uuid, (r->>2)::boolean, r->>3, (r->>4)::integer, (r->>5)::timestamptz,
                    (r->>6)::timestamptz FROM jsonb_array_elements($1) r",
    // DiaryPages
    "INSERT INTO diary_pages(diary_id, page_no, body, updated_at)
                SELECT (r->>0)::uuid, (r->>1)::integer, r->2, (r->>3)::timestamptz FROM jsonb_array_elements($1) r",
    // Safes
    "INSERT INTO safes(owner_id, name, color, size, body, updated_at)
                SELECT (r->>0)::uuid, r->>1, r->>2, r->>3, r->4, (r->>5)::timestamptz FROM jsonb_array_elements($1) r",
    // PageFiles
    "INSERT INTO page_files(id, owner_id, mime)
                SELECT r->>0, (r->>1)::uuid, r->>2 FROM jsonb_array_elements($1) r",
    // PrototypeDiaries
    "INSERT INTO prototype_diaries(id, owner_id, body, updated_at)
                SELECT r->>0, (r->>1)::uuid, r->2, (r->>3)::timestamptz FROM jsonb_array_elements($1) r",
    // DiaryShares
    "INSERT INTO diary_shares(diary_id, to_friends, on_radar, page_no, snapshot, revision, updated_at)
                SELECT d.id, true, true, (r->>1)::integer,
                    jsonb_set(r->2, '{title}', to_jsonb(COALESCE(r->2->>'title', d.title))), (r->>3)::uuid, (r->>4)::timestamptz
                FROM jsonb_array_elements($1) r JOIN diaries d ON d.id = (r->>0)::uuid",
    // Friendships
    "INSERT INTO friendships(id, user_a, user_b, requested_by, status, updated_at)
                SELECT (r->>0)::uuid, (r->>1)::uuid, (r->>2)::uuid, (r->>3)::uuid, r->>4, (r->>5)::timestamptz
                FROM jsonb_array_elements($1) r",
    // Messages
    "INSERT INTO messages(id, friendship_id, sender_id, body, goods_title, sent_at)
                SELECT (r->>0)::uuid, (r->>1)::uuid, (r->>2)::uuid, r->>3, r->>4, (r->>5)::timestamptz FROM jsonb_array_elements($1) r",
    // Guestbook
    "INSERT INTO guestbook(diary_id, visitor_id, note, updated_at)
                SELECT (r->>0)::uuid, (r->>1)::uuid, r->>2, (r->>3)::timestamptz FROM jsonb_array_elements($1) r",
    // DiaryVisits
    "INSERT INTO diary_visits(visitor_id, diary_id, visited_at)
                SELECT (r->>0)::uuid, (r->>1)::uuid, (r->>2)::timestamptz FROM jsonb_array_elements($1) r",
];

impl TargetTable {
    pub const fn getTableName(self) -> &'static str {
        TABLE_NAMES[self as usize]
    }

    fn getInsertStatement(self) -> &'static str {
        INSERT_STATEMENTS[self as usize]
    }

    /// Rows this import is responsible for (the API's own samples excluded).
    fn getCountStatement(self) -> String {
        match self {
            TargetTable::Stickers => format!("SELECT count(*) FROM stickers WHERE engine <> '{}'", StickerEngine::Sample.getText()),
            _ => format!("SELECT count(*) FROM {}", self.getTableName()),
        }
    }
}

/// The open import transaction on the v2 database.
pub struct ImportTarget {
    transaction: Transaction<'static, Postgres>,
}

impl ImportTarget {
    pub async fn begin(databasePool: &PgPool) -> Result<Self, sqlx::Error> {
        Ok(Self { transaction: databasePool.begin().await? })
    }

    /// Whether the v2 database holds nothing but the API's samples.
    pub async fn isEmpty(&mut self) -> Result<bool, sqlx::Error> {
        let (hasData,): (bool,) = sqlx::query_as(
            "SELECT EXISTS(SELECT 1 FROM users) OR EXISTS(SELECT 1 FROM products)
                 OR EXISTS(SELECT 1 FROM catalog_offers) OR EXISTS(SELECT 1 FROM stickers WHERE engine <> $1)",
        )
        .bind(StickerEngine::Sample.getText())
        .fetch_one(&mut *self.transaction).await?;
        Ok(!hasData)
    }

    /// Inserts rows (serialised as JSON arrays or records) in batches.
    pub async fn insertRows<Row: Serialize>(&mut self, targetTable: TargetTable, rows: &[Row]) -> Result<(), sqlx::Error> {
        for batch in rows.chunks(ImportLimit::BatchRows.getCount()) {
            let batchJson = serde_json::to_value(batch).map_err(|failure| sqlx::Error::Encode(Box::new(failure)))?;
            sqlx::query(targetTable.getInsertStatement()).bind(batchJson).execute(&mut *self.transaction).await?;
        }
        Ok(())
    }

    pub async fn countRows(&mut self, targetTable: TargetTable) -> Result<i64, sqlx::Error> {
        let (rowCount,): (i64,) = sqlx::query_as(sqlx::AssertSqlSafe(targetTable.getCountStatement()))
            .fetch_one(&mut *self.transaction).await?;
        Ok(rowCount)
    }

    pub fn getConnection(&mut self) -> &mut sqlx::PgConnection {
        &mut self.transaction
    }

    pub async fn commit(self) -> Result<(), sqlx::Error> {
        self.transaction.commit().await
    }

    pub async fn rollback(self) -> Result<(), sqlx::Error> {
        self.transaction.rollback().await
    }
}
