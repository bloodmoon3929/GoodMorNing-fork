//! Reading the legacy (Python API) database for `import-legacy`. Read only:
//! every statement is a plain SELECT. Product ids are derived in SQL
//! (`md5('goodmorning:product:' || id)::uuid`) so every table that points
//! at a legacy product or variant gets the same v2 product id.

use chrono::{DateTime, Utc};
use serde_json::Value;
use sqlx::postgres::PgRow;
use sqlx::{FromRow, PgPool};
use uuid::Uuid;

/// owner, bound user id, binding time
pub type LegacyOwnerRow = (String, Option<Uuid>, Option<DateTime<Utc>>);
/// user id, owner, display name, created, avatar, profile ready, terms, privacy,
/// agreed, deleting, deletion requested, collector public id
pub type LegacyProfileRow = (
    Uuid, String, String, DateTime<Utc>, Option<Vec<u8>>, bool, Option<String>, Option<String>,
    Option<DateTime<Utc>>, bool, Option<DateTime<Utc>>, Option<Uuid>,
);
/// provider, subject, user id, created
pub type LegacyIdentityRow = (String, String, Uuid, DateTime<Utc>);
/// token hash (hex), user id, created, expires, last seen, revoked
pub type LegacySessionRow = (String, Uuid, DateTime<Utc>, DateTime<Utc>, DateTime<Utc>, Option<DateTime<Utc>>);
/// owner hash (hex), expires
pub type LegacyRetiredRow = (String, DateTime<Utc>);
/// id, name, kind, engine, created, metadata, owner
pub type LegacyAssetRow = (String, String, String, String, DateTime<Utc>, Value, Option<String>);
/// owner, asset id, deleted at
pub type LegacyTrashRow = (String, String, DateTime<Utc>);
/// asset id, owner, method, snapshot, confirmed, v2 product id
pub type LegacyGoodsLinkRow = (String, String, String, Value, DateTime<Utc>, Option<Uuid>);
/// owner, page key, body, updated
pub type LegacyPageRow = (String, String, Value, DateTime<Utc>);
/// id, owner, mime
pub type LegacyFileRow = (String, String, String);
/// id, body, updated, owner
pub type LegacyPrototypeRow = (String, Value, DateTime<Utc>, Option<String>);
/// owner, snapshot, updated
pub type LegacyPublicationRow = (String, Value, DateTime<Utc>);
/// id, owner a, owner b, requested by, status, updated
pub type LegacyFriendshipRow = (Uuid, String, String, String, String, DateTime<Utc>);
/// id, friendship, sender, text, goods title, sent
pub type LegacyMessageRow = (Uuid, Uuid, String, String, Option<String>, DateTime<Utc>);
/// diary owner, diary ('' or 32 hex), visitor, note, updated
pub type LegacyGuestbookRow = (String, String, String, String, DateTime<Utc>);
/// visitor, diary owner, visited
pub type LegacyVisitRow = (String, String, DateTime<Utc>);
/// v2 product id, barcode
pub type LegacyBarcodeRow = (Uuid, String);

/// Every typed legacy read.
#[derive(Clone, Copy, Debug)]
pub enum LegacyQuery {
    Owners,
    Profiles,
    Identities,
    Sessions,
    RetiredVisitors,
    Assets,
    Trash,
    GoodsLinks,
    Pages,
    Files,
    Prototypes,
    Publications,
    Friendships,
    Messages,
    Guestbook,
    Visits,
    Barcodes,
}

/// Legacy tables copied as JSON records (`to_jsonb`), already in v2 shape.
#[derive(Clone, Copy, Debug)]
pub enum LegacyRecordQuery {
    Products,
    ProductLinks,
    ProductHistory,
    CatalogMalls,
    CatalogOffers,
    CatalogOfferHistory,
    CatalogCollectJobs,
    CatalogRawListings,
    CatalogQueryCache,
    CatalogQueryOffers,
    CatalogImages,
    CatalogEmbeddings,
}

/// SELECT statements in the same order as the `LegacyQuery` variants.
const QUERY_STATEMENTS: [&str; 17] = [
    // Owners: every owner string any legacy table mentions
    "SELECT o.owner, b.user_id, b.created_at FROM (
        SELECT owner FROM app_owner_bindings UNION SELECT owner FROM ownership
        UNION SELECT owner FROM notebook_pages UNION SELECT owner FROM notebook_files
        UNION SELECT owner FROM asset_trash UNION SELECT owner FROM asset_product_links
        UNION SELECT owner FROM account_profiles) o
     LEFT JOIN app_owner_bindings b ON b.owner = o.owner ORDER BY o.owner",
    // Profiles
    "SELECT p.user_id, p.owner, p.display_name, p.created_at, p.avatar, p.profile_ready, p.terms_version,
        p.privacy_version, p.agreed_at, p.deleting, p.deletion_requested_at, c.public_id
     FROM account_profiles p LEFT JOIN collector_profiles c ON c.owner = p.owner ORDER BY p.created_at",
    // Identities
    "SELECT provider, subject, user_id, created_at FROM auth_identities",
    // Sessions
    "SELECT token_hash, user_id, created_at, expires_at, last_seen, revoked_at FROM account_sessions",
    // RetiredVisitors
    "SELECT owner_hash, expires_at FROM retired_guest_owners",
    // Assets (with their owner)
    "SELECT a.id, a.name, a.kind, a.engine, a.created, a.metadata, o.owner FROM assets a
     LEFT JOIN ownership o ON o.kind = 'asset' AND o.ident = a.id ORDER BY a.created, a.id",
    // Trash
    "SELECT owner, asset_id, deleted_at FROM asset_trash",
    // GoodsLinks (with the v2 product of the linked variant)
    "SELECT l.asset_id, l.owner, l.method, l.snapshot, l.confirmed_at,
        CASE WHEN v.product_id IS NULL THEN NULL ELSE md5('goodmorning:product:' || v.product_id)::uuid END
     FROM asset_product_links l LEFT JOIN catalog_variants v ON v.id = l.variant_id",
    // Pages (oldest first, so a newer row for the same page wins)
    "SELECT owner, page_key, body, updated FROM notebook_pages ORDER BY owner, updated, page_key",
    // Files
    "SELECT id, owner, mime FROM notebook_files",
    // Prototypes (the first editor's diaries, with their owner)
    "SELECT d.id, d.body, d.updated, o.owner FROM diaries d
     LEFT JOIN ownership o ON o.kind = 'diary' AND o.ident = d.id",
    // Publications
    "SELECT owner, snapshot, updated_at FROM collector_profiles WHERE snapshot IS NOT NULL",
    // Friendships
    "SELECT id, owner_a, owner_b, requested_by, status, updated_at FROM collector_friendships",
    // Messages
    "SELECT id, friendship, sender, message, goods_title, sent_at FROM collector_messages",
    // Guestbook
    "SELECT diary_owner, diary, visitor, note, updated_at FROM collector_guestbook",
    // Visits
    "SELECT visitor, diary_owner, visited_at FROM collector_visits",
    // Barcodes
    "SELECT md5('goodmorning:product:' || product_id)::uuid, barcode FROM catalog_variants
     WHERE barcode IS NOT NULL ORDER BY created_at, id",
];

/// Record selections in the same order as the `LegacyRecordQuery` variants;
/// each is wrapped as `SELECT to_jsonb(record) FROM (…) record`.
const RECORD_SELECTIONS: [&str; 12] = [
    // Products
    "SELECT md5('goodmorning:product:' || p.id)::uuid AS id, left(p.name, 300) AS title,
        NULLIF(left(btrim(p.maker), 120), '') AS brand, NULLIF(left(p.description, 2000), '') AS description,
        p.state AS status, CASE WHEN p.id LIKE 'managed-%' THEN 'manual' ELSE 'seed' END AS source,
        1 AS version, p.created_at, p.updated_at FROM catalog_products p",
    // ProductLinks: the management link of each variant and the offers matched to it
    "SELECT DISTINCT ON (product_id, url) product_id, url, label, affiliate, created_at FROM (
        SELECT md5('goodmorning:product:' || v.product_id)::uuid AS product_id, v.attrs ->> 'management_url' AS url,
            NULL::text AS label, false AS affiliate, v.created_at FROM catalog_variants v
        UNION ALL SELECT md5('goodmorning:product:' || v.product_id)::uuid, o.url, left(o.title, 300), o.affiliate, o.created_at
            FROM catalog_offers o JOIN catalog_variants v ON v.id = o.variant_id
     ) l WHERE url ~ '^https?://' ORDER BY product_id, url, created_at",
    // ProductHistory
    "SELECT md5('goodmorning:product:' || p.id)::uuid AS product_id, a.action, a.after_data AS snapshot, a.created_at
     FROM catalog_admin_audit a JOIN catalog_products p ON p.id = a.product_id",
    // CatalogMalls
    "SELECT * FROM catalog_malls",
    // CatalogOffers (the variant becomes its v2 product)
    "SELECT o.id, o.mall_id, o.external_id,
        CASE WHEN v.product_id IS NULL THEN NULL ELSE md5('goodmorning:product:' || v.product_id)::uuid END AS product_id,
        o.title, o.title_search, o.url, o.image_url, o.price, o.currency, o.shipping_fee, o.availability, o.affiliate,
        o.observed_at, o.created_at
     FROM catalog_offers o LEFT JOIN catalog_variants v ON v.id = o.variant_id",
    // CatalogOfferHistory (new ids)
    "SELECT offer_id, price, shipping_fee, availability, observed_at FROM catalog_offer_history ORDER BY id",
    // CatalogCollectJobs
    "SELECT * FROM catalog_collect_jobs",
    // CatalogRawListings (new ids)
    "SELECT job_id, offer_id, payload, match_state, collected_at FROM catalog_raw_listings ORDER BY id",
    // CatalogQueryCache
    "SELECT * FROM catalog_query_cache",
    // CatalogQueryOffers
    "SELECT * FROM catalog_query_offers",
    // CatalogImages
    "SELECT * FROM catalog_images",
    // CatalogEmbeddings (vectors as text, parsed back by pgvector)
    "SELECT offer_id, kind, model, revision, content_hash, dimensions, vector::text AS vector, created_at
     FROM catalog_embeddings",
];

impl LegacyQuery {
    fn getStatement(self) -> &'static str {
        QUERY_STATEMENTS[self as usize]
    }
}

impl LegacyRecordQuery {
    fn getStatement(self) -> String {
        format!("SELECT to_jsonb(record) FROM ({}) record", RECORD_SELECTIONS[self as usize])
    }
}

pub struct LegacySource<'pool> {
    databasePool: &'pool PgPool,
}

impl<'pool> LegacySource<'pool> {
    pub fn new(databasePool: &'pool PgPool) -> Self {
        Self { databasePool }
    }

    /// Every row of one typed legacy read.
    pub async fn fetchRows<Row>(&self, legacyQuery: LegacyQuery) -> Result<Vec<Row>, sqlx::Error>
    where
        Row: for<'row> FromRow<'row, PgRow> + Send + Unpin,
    {
        if self.isOptionalTableMissing(legacyQuery).await? {
            return Ok(Vec::new());
        }
        sqlx::query_as(legacyQuery.getStatement()).fetch_all(self.databasePool).await
    }

    // Older deployments predate these features; other missing tables remain errors.
    async fn isOptionalTableMissing(&self, legacyQuery: LegacyQuery) -> Result<bool, sqlx::Error> {
        let optionalTable = match legacyQuery {
            LegacyQuery::Guestbook => Some("public.collector_guestbook"),
            LegacyQuery::Visits => Some("public.collector_visits"),
            _ => None,
        };
        if let Some(table) = optionalTable {
            let exists: bool = sqlx::query_scalar("SELECT to_regclass($1) IS NOT NULL")
                .bind(table).fetch_one(self.databasePool).await?;
            return Ok(!exists);
        }
        Ok(false)
    }

    /// Every row of one copied table, as JSON records in v2 column names.
    pub async fn fetchRecords(&self, recordQuery: LegacyRecordQuery) -> Result<Vec<Value>, sqlx::Error> {
        let rows: Vec<(Value,)> = sqlx::query_as(sqlx::AssertSqlSafe(recordQuery.getStatement()))
            .fetch_all(self.databasePool).await?;
        Ok(rows.into_iter().map(|(record,)| record).collect())
    }
}
