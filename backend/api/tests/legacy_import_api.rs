//! Stage 5: `import-legacy` from a legacy (Python API) database built from
//! tests/fixtures/legacy_schema.sql, a dry run that writes nothing, the
//! real import, and the imported data served by the HTTP API.

#![allow(non_snake_case)]

mod support;

use axum::http::StatusCode;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use sqlx::{Connection, Executor, PgConnection, PgPool};
use uuid::Uuid;

use goodmorning_api::database::connectDatabase;
use goodmorning_api::model::{ImportOptions, ImportReport};
use goodmorning_api::service::account_erasure::maintainAccounts;
use goodmorning_api::service::legacy_import::importLegacyDatabase;
use goodmorning_api::service::token_service::issueVisitorToken;
use support::{POLICY, TestServer, repositoryRoot};

const ACCESS_KEY: &str = "integration-test-key";
const VISITOR_HEX: &str = "0123456789abcdef0123456789abcdef";
const PROMOTED_HEX: &str = "fedcba9876543210fedcba9876543210";
const MEMBER_OWNER: &str = "member-11111111111111111111111111111111";
const DELETED_OWNER: &str = "member-22222222222222222222222222222222";
const BOOK: &str = "abcdefabcdefabcdefabcdefabcdef01";
const FILE_ID: &str = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";
const STICKER_OF_VISITOR: &str = "11111111111111111111111111111111";
const STICKER_OF_MEMBER: &str = "22222222222222222222222222222222";
const PHOTO_IN_BIN: &str = "33333333333333333333333333333333";

struct LegacyDatabase {
    pool: PgPool,
    url: String,
    adminUrl: String,
    name: String,
}

/// Ids and tokens of the legacy collectors.
struct LegacyPeople {
    visitorUser: Uuid,
    memberUser: Uuid,
    promotedUser: Uuid,
    deletedUser: Uuid,
    memberToken: String,
    promotedToken: String,
    deletedToken: String,
    memberPublicId: Uuid,
    revision: Uuid,
}

impl LegacyDatabase {
    async fn create() -> Option<Self> {
        let adminUrl = std::env::var("TEST_DATABASE_URL").ok()?;
        let name = format!("goodmorning_legacy_test_{}", Uuid::new_v4().simple());
        let mut admin = PgConnection::connect(&adminUrl).await.unwrap();
        admin.execute(sqlx::AssertSqlSafe(format!("CREATE DATABASE {name}"))).await.unwrap();
        let (base, _) = adminUrl.rsplit_once('/').unwrap();
        let url = format!("{base}/{name}");
        let pool = connectDatabase(&url).await.unwrap();
        let schema = std::fs::read_to_string(repositoryRoot().join("backend/api/tests/fixtures/legacy_schema.sql")).unwrap();
        sqlx::raw_sql(sqlx::AssertSqlSafe(schema)).execute(&pool).await.unwrap();
        Some(Self { pool, url, adminUrl, name })
    }

    async fn drop(self) {
        self.pool.close().await;
        let mut admin = PgConnection::connect(&self.adminUrl).await.unwrap();
        admin.execute(sqlx::AssertSqlSafe(format!("DROP DATABASE IF EXISTS {} WITH (FORCE)", self.name))).await.unwrap();
    }
}

fn hashHex(text: &str) -> String {
    hex::encode(Sha256::digest(text.as_bytes()))
}

fn makeMemberToken() -> String {
    format!("member.{}{}", Uuid::new_v4().simple(), &Uuid::new_v4().simple().to_string()[..11])
}

fn makePeople() -> LegacyPeople {
    LegacyPeople {
        visitorUser: Uuid::new_v4(), memberUser: Uuid::new_v4(), promotedUser: Uuid::new_v4(), deletedUser: Uuid::new_v4(),
        memberToken: makeMemberToken(), promotedToken: makeMemberToken(), deletedToken: makeMemberToken(),
        memberPublicId: Uuid::new_v4(), revision: Uuid::new_v4(),
    }
}

/// Accounts: a visitor, a member, a promoted visitor and a withdrawn member.
fn buildAccountRows(people: &LegacyPeople) -> String {
    let (visitor, promoted) = (format!("guest-{VISITOR_HEX}"), format!("guest-{PROMOTED_HEX}"));
    let (uv, um, un, ud) = (people.visitorUser, people.memberUser, people.promotedUser, people.deletedUser);
    format!(r#"
        INSERT INTO app_users VALUES ('{uv}','guest',now()),('{um}','member',now()),('{un}','member',now()),('{ud}','member',now());
        INSERT INTO app_owner_bindings VALUES ('{visitor}','{uv}',now()),('{MEMBER_OWNER}','{um}',now()),('{promoted}','{un}',now()),('{DELETED_OWNER}','{ud}',now());
        INSERT INTO account_profiles(user_id, owner, display_name, avatar, profile_ready, terms_version, privacy_version, agreed_at) VALUES
            ('{um}','{MEMBER_OWNER}','수집가A','\xffd8ffe0',true,'{POLICY}','{POLICY}',now()),
            ('{un}','{promoted}','수집가B',NULL,true,'{POLICY}','{POLICY}',now()),
            ('{ud}','{DELETED_OWNER}','떠난회원',NULL,true,'{POLICY}','{POLICY}',now());
        INSERT INTO auth_identities VALUES ('kakao','k-100','{um}',now()),('naver','n-200','{un}',now()),('google','g-300','{ud}',now());
        INSERT INTO account_sessions(token_hash, user_id, expires_at) VALUES
            ('{}','{um}',now()+interval '7 days'),('{}','{un}',now()+interval '7 days'),
            ('{}','{ud}',now()+interval '7 days'),('{}','{um}',now()-interval '1 day');
        INSERT INTO retired_guest_owners VALUES ('{}',now()+interval '31 days'),('{}',now()-interval '1 day');
    "#, hashHex(&people.memberToken), hashHex(&people.promotedToken), hashHex(&people.deletedToken),
        hashHex(&makeMemberToken()), hashHex(&promoted), hashHex("guest-old"))
}

/// Stickers (one sample, one in the bin, one with goods), the first
/// editor's diary, an attachment and notebook pages of every key shape.
fn buildStudioRows() -> String {
    let visitor = format!("guest-{VISITOR_HEX}");
    format!(r#"
        INSERT INTO assets VALUES ('pochita','포치타','sticker','sam3d-sample',now(),'{{"sample":true}}'),
            ('{STICKER_OF_VISITOR}','방문자 스티커','sticker','sam2-gaussian',now()-interval '3 days','{{}}'),
            ('{STICKER_OF_MEMBER}','키링','sticker','sam2-gaussian',now()-interval '2 days',
             '{{"goods":{{"title":"테스트 굿즈","confirmed_by_user":true,"match_method":"manual","barcode":"04535123852138"}}}}'),
            ('{PHOTO_IN_BIN}','버린 사진','photo','photo',now()-interval '1 day','{{}}');
        INSERT INTO ownership VALUES ('asset','pochita','private'),('asset','{STICKER_OF_VISITOR}','{visitor}'),
            ('asset','{STICKER_OF_MEMBER}','{MEMBER_OWNER}'),('asset','{PHOTO_IN_BIN}','{MEMBER_OWNER}'),('diary','{visitor}-first','{visitor}');
        INSERT INTO asset_trash VALUES ('{MEMBER_OWNER}','{PHOTO_IN_BIN}',now()-interval '1 day');
        INSERT INTO diaries VALUES ('{visitor}-first','{{"id":"{visitor}-first","title":"나의 다이어리","placements":[{{"id":"a","asset_id":"pochita"}}]}}',now());
        INSERT INTO notebook_files VALUES ('{FILE_ID}','{MEMBER_OWNER}','photo.png','image/png');
        INSERT INTO notebook_pages VALUES
            ('{visitor}','story:chiikawa','{{"items":[{{"id":"s1","file":{{"__gmAsset":"{STICKER_OF_VISITOR}","part":"model"}}}}],"diaryLayout":[]}}',now()-interval '2 days'),
            ('{visitor}','page:2','{{"items":[],"diaryLayout":[]}}',now()-interval '1 day'),
            ('{visitor}','diary-cover','{{"title":"방문자 다이어리","items":[],"diaryLayout":[]}}',now()),
            ('{visitor}','home-note','{{"items":[{{"id":"door"}}],"diaryLayout":[],"cabinetStyle":{{"name":"금고","color":"rose","size":"wide"}}}}',now()),
            ('{MEMBER_OWNER}','book:{BOOK}:cover','{{"title":"여름 굿즈","items":[],"diaryLayout":[]}}',now()-interval '3 days'),
            ('{MEMBER_OWNER}','book:{BOOK}:page:1','{{"items":[{{"id":"k","file":{{"__gmAsset":"{STICKER_OF_MEMBER}","part":"model"}}}}],"diaryLayout":[{{"id":"p","file":{{"__gmFile":"{FILE_ID}"}}}}]}}',now()),
            ('{MEMBER_OWNER}','book:{BOOK}:page:2','{{"items":[],"diaryLayout":[]}}',now());
    "#)
}

/// A publication, a friendship with messages, guestbook notes on two
/// diaries, a visit, and a catalog product with barcode, offer and goods link.
fn buildSocialRows(people: &LegacyPeople) -> String {
    let promoted = format!("guest-{PROMOTED_HEX}");
    let (publicId, revision, friendship) = (people.memberPublicId, people.revision, Uuid::new_v4());
    let row = format!(r#"{{"kind":"sticker","media":{{"asset":"{STICKER_OF_MEMBER}"}},"x":10,"y":20,"size":30,"rotation":0,"caption":"","goods_title":"테스트 굿즈"}}"#);
    format!(r#"
        INSERT INTO collector_profiles VALUES
            ('{MEMBER_OWNER}','{publicId}','수집가A','{{"page":"book:{BOOK}:page:1","revision":"{revision}","title":"여름 굿즈","rows":[{row}]}}',now()),
            ('{promoted}','{}','수집가B',NULL,now());
        INSERT INTO collector_friendships VALUES ('{friendship}','{promoted}','{MEMBER_OWNER}','{promoted}','accepted',now());
        INSERT INTO collector_messages VALUES ('{}','{friendship}','{promoted}','안녕하세요',NULL,now()-interval '1 minute'),
            ('{}','{friendship}','{MEMBER_OWNER}','반가워요','테스트 굿즈',now());
        INSERT INTO collector_guestbook(diary_owner, visitor, visitor_name, note, updated_at, diary, diary_title) VALUES
            ('{MEMBER_OWNER}','{promoted}','수집가B','여름 굿즈 멋져요',now(),'{BOOK}','여름 굿즈'),
            ('{MEMBER_OWNER}','{promoted}','수집가B','첫 다이어리도 좋아요',now(),'',NULL);
        INSERT INTO collector_visits VALUES ('{promoted}','{MEMBER_OWNER}','{publicId}','여름 굿즈',now());
        INSERT INTO catalog_products VALUES ('managed-1','테스트 굿즈','반다이','설명','verified',now(),now());
        INSERT INTO catalog_variants(id, product_id, name, attrs, barcode, created_at)
            VALUES ('managed-v1','managed-1','기본','{{"management_url":"https://gashapon.jp/item/1"}}','4535123852138',now());
        INSERT INTO catalog_malls VALUES ('mall-1','쿠팡','https://www.coupang.com','api',now());
        INSERT INTO catalog_offers(id, mall_id, external_id, variant_id, title, title_search, url, price, observed_at, created_at)
            VALUES ('offer-1','mall-1','x1','managed-v1','테스트 굿즈 키링','테스트 굿즈 키링','https://www.coupang.com/vp/products/1',12000,now(),now());
        INSERT INTO catalog_offer_history(offer_id, price, availability, observed_at) VALUES ('offer-1',12000,'unknown',now());
        INSERT INTO catalog_embeddings VALUES ('offer-1','text','google/embeddinggemma-2','rev','hash',3,'[0.1,0.2,0.3]',now());
        INSERT INTO catalog_admin_audit(id, product_id, action, after_data) VALUES ('{}','managed-1','create','{{"name":"테스트 굿즈"}}');
        INSERT INTO asset_product_links VALUES ('{STICKER_OF_MEMBER}','{MEMBER_OWNER}','offer-1','managed-v1','manual',
            '{{"title":"테스트 굿즈","url":"https://www.coupang.com/vp/products/1","barcode":"04535123852138"}}',now());
    "#, Uuid::new_v4(), Uuid::new_v4(), Uuid::new_v4(), Uuid::new_v4())
}

/// The Python API's files: the erasure ledger and the administrator list.
fn writeDataFiles(server: &TestServer, people: &LegacyPeople) {
    let ledgerDirectory = server.dataPath().join("privacy-erasure");
    std::fs::create_dir_all(&ledgerDirectory).unwrap();
    let erasedAt = chrono::Utc::now().timestamp() as f64;
    let ledgerRecord = json!({"user_id": people.deletedUser, "owner_hash": hashHex(DELETED_OWNER), "at": erasedAt});
    std::fs::write(ledgerDirectory.join(format!("{}.json", people.deletedUser)), ledgerRecord.to_string()).unwrap();
    let admins = json!({"user_ids": [people.memberUser, Uuid::new_v4()]});
    std::fs::write(server.dataPath().join("catalog-admins.local.json"), admins.to_string()).unwrap();
}

async fn countUsers(server: &TestServer) -> i64 {
    let (userCount,): (i64,) = sqlx::query_as("SELECT count(*) FROM users").fetch_one(server.pool()).await.unwrap();
    userCount
}

fn findLine<'report>(importReport: &'report ImportReport, legacyTable: &str) -> (usize, usize, usize) {
    let sourceLine = importReport.findSourceLine(legacyTable).unwrap();
    (sourceLine.getReadRows(), sourceLine.getImportedRows(), sourceLine.getSkippedRows())
}

#[tokio::test]
async fn legacyDatabaseIsImportedAndServed() {
    let server = startServer!();
    let legacy = match LegacyDatabase::create().await {
        Some(legacy) => legacy,
        None => return,
    };
    let people = makePeople();
    for seedRows in [buildAccountRows(&people), buildStudioRows(), buildSocialRows(&people)] {
        sqlx::raw_sql(sqlx::AssertSqlSafe(seedRows)).execute(&legacy.pool).await.unwrap();
    }
    writeDataFiles(&server, &people);

    let dryRun = ImportOptions::new(legacy.url.clone(), server.dataPath());
    let dryReport = importLegacyDatabase(&legacy.pool, server.pool(), &dryRun).await.unwrap();
    assert!(dryReport.isConsistent() && !dryReport.isCommitted());
    assert_eq!(countUsers(&server).await, 0, "a dry run writes nothing");

    let mut applying = ImportOptions::new(legacy.url.clone(), server.dataPath());
    applying.enableApply();
    let importReport = importLegacyDatabase(&legacy.pool, server.pool(), &applying).await.unwrap();
    assert!(importReport.isConsistent() && importReport.isCommitted(), "{}", goodmorning_api::service::legacy_report::formatImportReport(&importReport));
    checkReport(&importReport);
    checkRows(&server, &people).await;
    checkMemberApi(&server, &people).await;
    checkVisitorApi(&server, &people).await;
    checkWithdrawnMember(&server, &people).await;

    let again = importLegacyDatabase(&legacy.pool, server.pool(), &applying).await;
    assert!(again.unwrap_err().contains("already has data"), "never imports into a used database");
    legacy.drop().await;
    server.stop().await;
}

fn checkReport(importReport: &ImportReport) {
    assert_eq!(findLine(importReport, "owners (all tables)"), (5, 5, 0));
    assert_eq!(findLine(importReport, "account_sessions"), (4, 3, 1), "the expired session is skipped");
    assert_eq!(findLine(importReport, "retired_guest_owners"), (2, 1, 1));
    assert_eq!(findLine(importReport, "assets"), (4, 3, 1), "the sample is seeded by the API");
    assert_eq!(findLine(importReport, "asset_trash"), (1, 1, 0));
    assert_eq!(findLine(importReport, "asset_product_links"), (1, 1, 0));
    assert_eq!(findLine(importReport, "assets.metadata.goods"), (1, 0, 1), "already linked");
    assert_eq!(findLine(importReport, "notebook_pages"), (7, 7, 0));
    assert_eq!(findLine(importReport, "catalog-admins.local.json"), (2, 1, 1));
    assert_eq!(findLine(importReport, "collector_guestbook"), (2, 2, 0));
    assert_eq!(importReport.getLedgerRecords(), 1);
}

#[tokio::test]
async fn importFromBeforeGuestbookAndVisitsWereAdded() {
    let server = startServer!();
    let legacy = match LegacyDatabase::create().await {
        Some(legacy) => legacy,
        None => return,
    };
    sqlx::raw_sql("DROP TABLE collector_guestbook; DROP TABLE collector_visits")
        .execute(&legacy.pool).await.unwrap();
    let people = makePeople();
    for rows in [buildAccountRows(&people), buildStudioRows()] {
        sqlx::raw_sql(sqlx::AssertSqlSafe(rows)).execute(&legacy.pool).await.unwrap();
    }
    let mut options = ImportOptions::new(legacy.url.clone(), server.dataPath());
    let dry = importLegacyDatabase(&legacy.pool, server.pool(), &options).await.unwrap();
    assert!(dry.isConsistent() && !dry.isCommitted());
    assert_eq!(countUsers(&server).await, 0);
    options.enableApply();
    let applied = importLegacyDatabase(&legacy.pool, server.pool(), &options).await.unwrap();
    assert!(applied.isConsistent() && applied.isCommitted());
    assert!(countUsers(&server).await > 0);
    let missing: bool = sqlx::query_scalar("SELECT to_regclass('public.collector_guestbook') IS NULL AND to_regclass('public.collector_visits') IS NULL")
        .fetch_one(&legacy.pool).await.unwrap();
    assert!(missing, "the source database must not be changed");
    legacy.drop().await;
    server.stop().await;
}

async fn checkRows(server: &TestServer, people: &LegacyPeople) {
    let counts: (i64, i64, i64, i64, i64, i64) = sqlx::query_as(
        "SELECT (SELECT count(*) FROM diaries), (SELECT count(*) FROM diary_pages), (SELECT count(*) FROM safes),
                (SELECT count(*) FROM product_barcodes), (SELECT count(*) FROM product_links), (SELECT count(*) FROM catalog_embeddings)",
    )
    .fetch_one(server.pool()).await.unwrap();
    assert_eq!(counts, (6, 4, 1, 1, 2, 1), "5 first diaries + 1 book, 4 pages, 1 safe, barcode, 2 links, vector");
    let goods: (String, Option<String>, bool) = sqlx::query_as(
        "SELECT g.match_method, g.gtin, g.product_id IS NOT NULL FROM sticker_goods g WHERE g.sticker_id = $1 AND g.user_id = $2",
    )
    .bind(STICKER_OF_MEMBER).bind(people.memberUser).fetch_one(server.pool()).await.unwrap();
    assert_eq!(goods, ("manual".into(), Some("04535123852138".into()), true));
    let share: (Uuid, i32, String) = sqlx::query_as("SELECT revision, page_no, snapshot ->> 'title' FROM diary_shares WHERE diary_id = $1")
        .bind(Uuid::parse_str(BOOK).unwrap()).fetch_one(server.pool()).await.unwrap();
    assert_eq!(share, (people.revision, 1, "여름 굿즈".into()));
    let admin: (i64,) = sqlx::query_as("SELECT count(*) FROM catalog_admins WHERE user_id = $1").bind(people.memberUser).fetch_one(server.pool()).await.unwrap();
    assert_eq!(admin.0, 1);
}

async fn checkMemberApi(server: &TestServer, people: &LegacyPeople) {
    let me = server.send("GET", "/auth/me", Some(&people.memberToken), None).await;
    assert_eq!(me.status, StatusCode::OK, "the member stays signed in");
    assert_eq!(me.json(), json!({"kind": "member", "name": "수집가A", "profile_ready": true, "has_avatar": true, "provider": "kakao", "profile_created": true}));
    let books = server.send("GET", "/api/notebook/books", Some(&people.memberToken), None).await.json();
    assert_eq!(books, json!([{"id": "", "title": "나의 수집 다이어리", "design": "forest"}, {"id": BOOK, "title": "여름 굿즈", "design": "forest"}]));
    let pageKeys = server.send("GET", &format!("/api/notebook/pages?book={BOOK}"), Some(&people.memberToken), None).await.json();
    assert_eq!(pageKeys, json!([format!("book:{BOOK}:page:1"), format!("book:{BOOK}:page:2")]));
    let page = server.send("GET", &format!("/api/notebook/pages/book:{BOOK}:page:1"), Some(&people.memberToken), None).await.json();
    assert_eq!(page["diaryLayout"][0]["file"]["__gmFile"], FILE_ID);
    let assets = server.send("GET", "/api/assets?include_deleted=true", Some(&people.memberToken), None).await.json();
    let assetIds: Vec<&str> = assets.as_array().unwrap().iter().filter_map(|asset| asset["id"].as_str()).collect();
    assert!(assetIds.contains(&STICKER_OF_MEMBER) && assetIds.contains(&PHOTO_IN_BIN) && !assetIds.contains(&STICKER_OF_VISITOR));
    let keyring = assets.as_array().unwrap().iter().find(|asset| asset["id"] == STICKER_OF_MEMBER).unwrap();
    assert_eq!(keyring["metadata"]["goods"]["title"], "테스트 굿즈");
    let trash = server.send("GET", "/api/trash", Some(&people.memberToken), None).await.json();
    assert_eq!(trash[0]["id"], PHOTO_IN_BIN);
    checkCollectorApi(server, people).await;
}

async fn checkCollectorApi(server: &TestServer, people: &LegacyPeople) {
    let publication = server.send("GET", "/api/collectors/publication", Some(&people.memberToken), None).await.json();
    assert_eq!(publication["page"], format!("book:{BOOK}:page:1"));
    let guestbook = server.send("GET", "/api/collectors/guestbook", Some(&people.memberToken), None).await;
    let guestbookText = String::from_utf8_lossy(&guestbook.bytes).to_string();
    assert!(guestbookText.contains("여름 굿즈 멋져요") && guestbookText.contains("첫 다이어리도 좋아요"), "{guestbookText}");
    let friends = server.send("GET", "/api/collectors/friends", Some(&people.promotedToken), None).await.json();
    assert_eq!((friends[0]["id"].as_str(), friends[0]["state"].as_str()), (Some(people.memberPublicId.to_string().as_str()), Some("accepted")));
    let thread = friends[0]["thread"].as_str().unwrap().to_owned();
    let messages = server.send("GET", &format!("/api/collectors/messages/{thread}"), Some(&people.memberToken), None).await.json();
    assert_eq!(messages["messages"].as_array().unwrap().len(), 2);
    let diary = server.send("GET", &format!("/api/collectors/diaries/{}", people.memberPublicId), Some(&people.promotedToken), None).await;
    assert_eq!(diary.status, StatusCode::OK, "{}", diary.detail());
    assert_eq!((diary.json()["revision"].as_str(), diary.json()["title"].as_str()), (Some(people.revision.to_string().as_str()), Some("여름 굿즈")));
    let barcode = server.send("GET", "/api/goods/barcodes/4535123852138", Some(&people.memberToken), None).await;
    assert_eq!((barcode.status, barcode.json()["item"]["title"].as_str()), (StatusCode::OK, Some("테스트 굿즈")));
}

async fn checkVisitorApi(server: &TestServer, people: &LegacyPeople) {
    let nowSeconds = chrono::Utc::now().timestamp();
    let visitorToken = issueVisitorToken(ACCESS_KEY, VISITOR_HEX, nowSeconds);
    let books = server.send("GET", "/api/notebook/books", Some(&visitorToken), None).await.json();
    assert_eq!(books, json!([{"id": "", "title": "방문자 다이어리", "design": "forest"}]));
    let pageKeys = server.send("GET", "/api/notebook/pages", Some(&visitorToken), None).await.json();
    assert_eq!(pageKeys, json!(["story:chiikawa", "page:2"]));
    let firstPage = server.send("GET", "/api/notebook/pages/story:chiikawa", Some(&visitorToken), None).await.json();
    assert_eq!(firstPage["items"][0]["file"]["__gmAsset"], STICKER_OF_VISITOR);
    let safe = server.send("GET", "/api/notebook/pages/home-note", Some(&visitorToken), None).await.json();
    assert_eq!(safe["cabinetStyle"], json!({"name": "금고", "color": "rose", "size": "wide"}));
    let prototypes = server.send("GET", "/api/diaries", Some(&visitorToken), None).await.json();
    assert_eq!(prototypes[0]["placements"][0]["asset_id"], "pochita");
    let visitorRow: (Uuid,) = sqlx::query_as("SELECT id FROM users WHERE legacy_owner = $1")
        .bind(format!("guest-{VISITOR_HEX}")).fetch_one(server.pool()).await.unwrap();
    assert_eq!(visitorRow.0, people.visitorUser, "bound visitors keep their id");
    let promotedVisitorToken = issueVisitorToken(ACCESS_KEY, PROMOTED_HEX, nowSeconds);
    let promoted = server.send("GET", "/auth/me", Some(&promotedVisitorToken), None).await;
    assert_eq!(promoted.status, StatusCode::UNAUTHORIZED, "a promoted visitor's old token stays retired");
}

async fn checkWithdrawnMember(server: &TestServer, people: &LegacyPeople) {
    let deleted = server.send("GET", "/auth/me", Some(&people.deletedToken), None).await;
    assert_eq!(deleted.status, StatusCode::UNAUTHORIZED, "the erasure ledger keeps a withdrawn member out");
    maintainAccounts(&server.appState).await.unwrap();
    let remaining: (i64,) = sqlx::query_as("SELECT count(*) FROM users WHERE id = $1").bind(people.deletedUser).fetch_one(server.pool()).await.unwrap();
    assert_eq!(remaining.0, 0, "maintenance finishes the erasure");
    let ledgerFile = server.dataPath().join("privacy-erasure").join(format!("{}.json", people.deletedUser));
    assert!(ledgerFile.is_file(), "the record stays for 31 days");
    let retired: (i64,) = sqlx::query_as("SELECT count(*) FROM retired_visitors WHERE owner_hash = $1")
        .bind(Sha256::digest(DELETED_OWNER.as_bytes()).to_vec()).fetch_one(server.pool()).await.unwrap();
    assert_eq!(retired.0, 1);
}

#[tokio::test]
async fn withdrawalWritesTheErasureLedger() {
    let server = startServer!();
    let member = server.insertMember("떠날 회원", true, Some(("kakao", "k-erase"))).await;
    let body = json!({"confirmation": "떠날 회원", "acknowledged": true});
    let reply = server.send("POST", "/auth/delete", Some(&member.token), Some(body)).await;
    assert_eq!(reply.status, StatusCode::OK, "{}", reply.detail());
    let ledgerFile = server.dataPath().join("privacy-erasure").join(format!("{}.json", member.userId));
    let ledgerRecord: Value = serde_json::from_slice(&std::fs::read(&ledgerFile).unwrap()).unwrap();
    assert_eq!(ledgerRecord["user_id"], member.userId.to_string());
    assert!(ledgerRecord["owner_hash"].is_null() && ledgerRecord["at"].as_f64().unwrap() > 0.0);
    // A restored backup brings the member back; the ledger erases them again.
    sqlx::query("INSERT INTO users(id, kind, display_name, profile_ready) VALUES($1, 'member', '복원', true)")
        .bind(member.userId).execute(server.pool()).await.unwrap();
    maintainAccounts(&server.appState).await.unwrap();
    let remaining: (i64,) = sqlx::query_as("SELECT count(*) FROM users WHERE id = $1").bind(member.userId).fetch_one(server.pool()).await.unwrap();
    assert_eq!(remaining.0, 0);
    server.stop().await;
}
