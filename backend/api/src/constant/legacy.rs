//! Fixed strings and limits of the one-time legacy import
//! (`goodmorning-api import-legacy`) and of the privacy erasure ledger.

/// Command-line words, owner strings and messages of the import.
#[derive(Clone, Copy, Debug)]
pub enum ImportText {
    Command,
    FromFlag,
    ApplyFlag,
    CatalogAdminsFlag,
    LegacyUrlVariable,
    CatalogAdminsFile,
    PrivateOwner,
    VisitorOwnerPrefix,
    MemberOwnerPrefix,
    LocalKind,
    UsageMessage,
    MissingSourceMessage,
    UnknownArgumentMessage,
    NotEmptyMessage,
    MismatchMessage,
    DryRunMessage,
    AppliedMessage,
    MigrationsPendingMessage,
    CatalogAdminsUnreadableMessage,
    UnmappedOwner,
    InvalidValue,
    Expired,
    SampleSticker,
    Duplicate,
    MissingDiary,
    OverLimit,
    MissingParent,
    NotMember,
    NotebookTargets,
}

/// Texts in the same order as the variants above.
const IMPORT_TEXTS: [&str; 29] = [
    "import-legacy", // Command
    "--from", // FromFlag
    "--apply", // ApplyFlag
    "--catalog-admins", // CatalogAdminsFlag
    "GOODMORNING_LEGACY_DATABASE_URL", // LegacyUrlVariable
    "catalog-admins.local.json", // CatalogAdminsFile
    "private", // PrivateOwner
    "guest-", // VisitorOwnerPrefix
    "member-", // MemberOwnerPrefix
    "local", // LocalKind
    "usage: goodmorning-api import-legacy [--from <legacy database url>] [--apply] [--catalog-admins <file>]", // UsageMessage
    "the legacy database is missing: pass --from or set GOODMORNING_LEGACY_DATABASE_URL", // MissingSourceMessage
    "unknown import-legacy argument", // UnknownArgumentMessage
    "the v2 database already has data; import-legacy only writes into an empty database", // NotEmptyMessage
    "row counts differ: nothing was committed", // MismatchMessage
    "dry run: every change was rolled back (add --apply to commit)", // DryRunMessage
    "import committed", // AppliedMessage
    "database migrations are pending: run `goodmorning-api migrate` first", // MigrationsPendingMessage
    "the catalog administrator file could not be read", // CatalogAdminsUnreadableMessage
    "owner not imported", // UnmappedOwner
    "invalid value", // InvalidValue
    "expired", // Expired
    "sample sticker (seeded by the API)", // SampleSticker
    "duplicate", // Duplicate
    "diary not found", // MissingDiary
    "over the page limits", // OverLimit
    "parent row skipped", // MissingParent
    "not a member", // NotMember
    "diaries + diary_pages + safes", // NotebookTargets
];

impl ImportText {
    pub const fn getText(self) -> &'static str {
        IMPORT_TEXTS[self as usize]
    }
}

/// Numeric limits of the import.
#[derive(Clone, Copy, Debug)]
pub enum ImportLimit {
    BatchRows,
    OwnerHexDigits,
    DigestHexDigits,
    DisplayNameCharacters,
    StickerNameCharacters,
    ProductTitleCharacters,
    SubjectCharacters,
}

/// Values in the same order as the variants above.
const IMPORT_LIMIT_VALUES: [usize; 7] = [
    200, // BatchRows
    32, // OwnerHexDigits
    64, // DigestHexDigits
    24, // DisplayNameCharacters
    60, // StickerNameCharacters
    300, // ProductTitleCharacters
    255, // SubjectCharacters
];

impl ImportLimit {
    pub const fn getCount(self) -> usize {
        IMPORT_LIMIT_VALUES[self as usize]
    }
}

/// The privacy erasure ledger (`data/privacy-erasure/<user id>.json`),
/// kept outside the database so restoring an old backup cannot bring a
/// withdrawn member back.
#[derive(Clone, Copy, Debug)]
pub enum LedgerText {
    Folder,
    RecordExtension,
    TemporaryExtension,
}

impl LedgerText {
    pub const fn getText(self) -> &'static str {
        match self {
            LedgerText::Folder => "privacy-erasure",
            LedgerText::RecordExtension => "json",
            LedgerText::TemporaryExtension => "tmp",
        }
    }
}

/// How long a ledger record is kept (and its visitor owner blocked).
pub const LEDGER_KEEP_DAYS: i64 = 31;

/// The legacy tables (or parts of them) the import report lists.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LegacyTable {
    Owners,
    AccountProfiles,
    AuthIdentities,
    AccountSessions,
    RetiredGuestOwners,
    CatalogProducts,
    CatalogBarcodes,
    CatalogLinks,
    CatalogAdminAudit,
    CatalogAdminsFile,
    CatalogMalls,
    CatalogOffers,
    CatalogOfferHistory,
    CatalogCollectJobs,
    CatalogRawListings,
    CatalogQueryCache,
    CatalogQueryOffers,
    CatalogImages,
    CatalogEmbeddings,
    Assets,
    AssetTrash,
    AssetProductLinks,
    AssetGoodsMetadata,
    NotebookPages,
    NotebookFiles,
    PrototypeDiaries,
    CollectorProfiles,
    CollectorFriendships,
    CollectorMessages,
    CollectorGuestbook,
    CollectorVisits,
}

/// Labels in the same order as the variants above.
const LEGACY_TABLE_TEXTS: [&str; 31] = [
    "owners (all tables)", // Owners
    "account_profiles", // AccountProfiles
    "auth_identities", // AuthIdentities
    "account_sessions", // AccountSessions
    "retired_guest_owners", // RetiredGuestOwners
    "catalog_products", // CatalogProducts
    "catalog_variants (barcodes)", // CatalogBarcodes
    "variants + offers (links)", // CatalogLinks
    "catalog_admin_audit", // CatalogAdminAudit
    "catalog-admins.local.json", // CatalogAdminsFile
    "catalog_malls", // CatalogMalls
    "catalog_offers", // CatalogOffers
    "catalog_offer_history", // CatalogOfferHistory
    "catalog_collect_jobs", // CatalogCollectJobs
    "catalog_raw_listings", // CatalogRawListings
    "catalog_query_cache", // CatalogQueryCache
    "catalog_query_offers", // CatalogQueryOffers
    "catalog_images", // CatalogImages
    "catalog_embeddings", // CatalogEmbeddings
    "assets", // Assets
    "asset_trash", // AssetTrash
    "asset_product_links", // AssetProductLinks
    "assets.metadata.goods", // AssetGoodsMetadata
    "notebook_pages", // NotebookPages
    "notebook_files", // NotebookFiles
    "diaries (first editor)", // PrototypeDiaries
    "collector_profiles (published)", // CollectorProfiles
    "collector_friendships", // CollectorFriendships
    "collector_messages", // CollectorMessages
    "collector_guestbook", // CollectorGuestbook
    "collector_visits", // CollectorVisits
];

impl LegacyTable {
    pub const fn getText(self) -> &'static str {
        LEGACY_TABLE_TEXTS[self as usize]
    }
}
