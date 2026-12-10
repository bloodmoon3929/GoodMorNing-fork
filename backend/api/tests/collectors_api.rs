//! Stage 3 HTTP tests against a real PostgreSQL: the cross-cutting request
//! rules, collectors (publication, public diaries, visits, guestbook,
//! friends, messages) and the radar. Members are inserted directly (social
//! login arrives in stage 4). Each test makes its own database from
//! TEST_DATABASE_URL and its own data directory; without it they are skipped.

#![allow(non_snake_case)]

use std::path::{Path, PathBuf};

use axum::Router;
use axum::body::{Body, Bytes};
use axum::http::{HeaderMap, Request, StatusCode};
use http_body_util::BodyExt;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use sqlx::{Connection, Executor, PgConnection, PgPool};
use tower::ServiceExt;
use uuid::Uuid;

use goodmorning_api::buildRouter;
use goodmorning_api::config::AppConfig;
use goodmorning_api::database::{applyMigrations, connectDatabase};
use goodmorning_api::service::radar_service::deleteExpiredPresence;
use goodmorning_api::service::stopPresence;
use goodmorning_api::service::studio_maintenance::seedSampleStickers;
use goodmorning_api::state::AppState;

const APP_ORIGIN: &str = "https://niraaah.github.io";
const POLICY: &str = "2026-12-03-v4";
const COLLECTORS_ONLY: &str = "수집가 교류는 프로필 설정을 마친 후 이용할 수 있어요.";
const RADAR_ONLY: &str = "근처 알림은 소셜 로그인 후 켤 수 있어요.";
const UNAVAILABLE: &str = "현재 볼 수 있는 공개 다이어리가 없어요.";
const LOCATION_INVALID: &str = "위치를 확인하지 못했어요. 위치 정확도와 권한을 확인해 주세요.";
/// Seoul City Hall and points around it (rounded to 3 decimals).
const CITY_HALL: (f64, f64) = (37.566, 126.978);
const EAST_264_METERS: (f64, f64) = (37.566, 126.981);
const FAR_AWAY: (f64, f64) = (37.6, 127.1);

struct TestServer {
    router: Router,
    appState: AppState,
    adminUrl: String,
    databaseName: String,
    _dataDirectory: tempfile::TempDir,
}

struct Reply {
    status: StatusCode,
    headers: HeaderMap,
    bytes: Bytes,
}

#[derive(Clone)]
struct Collector {
    token: String,
    userId: Uuid,
    publicId: String,
}

impl Reply {
    fn json(&self) -> Value {
        serde_json::from_slice(&self.bytes).unwrap_or(Value::Null)
    }

    fn detail(&self) -> String {
        self.json()["detail"].as_str().unwrap_or_default().to_owned()
    }

    fn header(&self, name: &str) -> String {
        self.headers.get(name).and_then(|value| value.to_str().ok()).unwrap_or_default().to_owned()
    }
}

impl TestServer {
    async fn start() -> Option<Self> {
        let adminUrl = std::env::var("TEST_DATABASE_URL").ok()?;
        let databaseName = format!("goodmorning_api_test_{}", Uuid::new_v4().simple());
        let mut admin = PgConnection::connect(&adminUrl).await.unwrap();
        admin.execute(sqlx::AssertSqlSafe(format!("CREATE DATABASE {databaseName}"))).await.unwrap();
        let (base, _) = adminUrl.rsplit_once('/').unwrap();
        let databaseUrl = format!("{base}/{databaseName}");
        let databasePool = connectDatabase(&databaseUrl).await.unwrap();
        applyMigrations(&databasePool, &repositoryRoot().join("backend/db/migrations")).await.unwrap();
        let dataDirectory = tempfile::tempdir().unwrap();
        let mut appConfig = AppConfig::new(databaseUrl, dataDirectory.path().to_path_buf(), "integration-test-key".into());
        appConfig.pointSampleImagesAt(repositoryRoot().join("frontend/assets/samples"));
        let appState = AppState::new(databasePool, appConfig);
        seedSampleStickers(&appState).await.unwrap();
        let router = buildRouter(appState.clone());
        Some(Self { router, appState, adminUrl, databaseName, _dataDirectory: dataDirectory })
    }

    fn pool(&self) -> &PgPool {
        self.appState.getDatabasePool()
    }

    async fn sendRaw(&self, method: &str, path: &str, token: Option<&str>, origin: &str, body: Vec<u8>) -> Reply {
        let mut request = Request::builder().method(method).uri(path).header("origin", origin).header("host", "api.test");
        if let Some(token) = token {
            request = request.header("authorization", format!("Bearer {token}"));
        }
        let request = request.header("content-type", "application/json").body(Body::from(body)).unwrap();
        let response = self.router.clone().oneshot(request).await.unwrap();
        let (parts, body) = response.into_parts();
        Reply { status: parts.status, headers: parts.headers, bytes: body.collect().await.unwrap().to_bytes() }
    }

    async fn send(&self, method: &str, path: &str, token: Option<&str>, body: Option<Value>) -> Reply {
        let requestBody = body.map(|value| value.to_string().into_bytes()).unwrap_or_default();
        self.sendRaw(method, path, token, APP_ORIGIN, requestBody).await
    }

    async fn get(&self, path: &str, collector: &Collector) -> Reply {
        self.send("GET", path, Some(&collector.token), None).await
    }

    async fn post(&self, path: &str, collector: &Collector, body: Value) -> Reply {
        self.send("POST", path, Some(&collector.token), Some(body)).await
    }

    /// A member with a finished profile and a live session.
    async fn createMember(&self, nickname: &str) -> Collector {
        self.insertMember(nickname, true).await
    }

    async fn insertMember(&self, nickname: &str, profileReady: bool) -> Collector {
        let (userId, publicId): (Uuid, Uuid) = sqlx::query_as(
            "INSERT INTO users(kind, display_name, profile_ready, terms_version, privacy_version)
             VALUES('member', $1, $2, $3, $3) RETURNING id, public_id",
        )
        .bind(nickname).bind(profileReady).bind(POLICY)
        .fetch_one(self.pool()).await.unwrap();
        let secret = format!("{}{}", Uuid::new_v4().simple(), &Uuid::new_v4().simple().to_string()[..11]);
        let token = format!("member.{secret}");
        sqlx::query("INSERT INTO sessions(token_hash, user_id, expires_at) VALUES($1, $2, now() + interval '7 days')")
            .bind(Sha256::digest(token.as_bytes()).to_vec()).bind(userId)
            .execute(self.pool()).await.unwrap();
        Collector { token, userId, publicId: publicId.to_string() }
    }

    async fn savePage(&self, collector: &Collector, pageKey: &str, page: Value) {
        let reply = self.send("PUT", &format!("/api/notebook/pages/{pageKey}"), Some(&collector.token), Some(page)).await;
        assert_eq!(reply.status, StatusCode::OK, "{}", reply.detail());
    }

    /// Saves a page with the pochita sample sticker and a sample polaroid,
    /// then publishes it.
    async fn publishSamplePage(&self, collector: &Collector, pageKey: &str) -> Reply {
        self.savePage(collector, pageKey, samplePage()).await;
        self.post("/api/collectors/publication", collector, json!({"page": pageKey})).await
    }

    async fn startRadar(&self, collector: &Collector, duration: i64) -> String {
        let reply = self.post("/api/nearby/start", collector, json!({"consent": true, "radar": true, "duration": duration})).await;
        assert_eq!(reply.status, StatusCode::OK, "{}", reply.detail());
        reply.json()["lease"].as_str().unwrap().to_owned()
    }

    async fn updateRadar(&self, collector: &Collector, lease: &str, (latitude, longitude): (f64, f64)) -> Reply {
        self.post("/api/nearby/update", collector, json!({"lease": lease, "latitude": latitude, "longitude": longitude, "accuracy": 10})).await
    }

    /// Starts sharing at a position (both members must do this to see each other).
    async fn shareAt(&self, collector: &Collector, position: (f64, f64)) -> String {
        let lease = self.startRadar(collector, 900).await;
        let reply = self.updateRadar(collector, &lease, position).await;
        assert_eq!(reply.status, StatusCode::OK, "{}", reply.detail());
        lease
    }

    async fn makeFriends(&self, first: &Collector, second: &Collector) -> String {
        let (userA, userB) = (first.userId.min(second.userId), first.userId.max(second.userId));
        let (friendshipId,): (Uuid,) = sqlx::query_as(
            "INSERT INTO friendships(user_a, user_b, requested_by, status) VALUES($1, $2, $1, 'accepted') RETURNING id",
        )
        .bind(userA).bind(userB).fetch_one(self.pool()).await.unwrap();
        friendshipId.to_string()
    }

    async fn stop(self) {
        drop(self.router);
        self.appState.getDatabasePool().close().await;
        let mut admin = PgConnection::connect(&self.adminUrl).await.unwrap();
        let dropDatabase = format!("DROP DATABASE IF EXISTS {} WITH (FORCE)", self.databaseName);
        admin.execute(sqlx::AssertSqlSafe(dropDatabase)).await.unwrap();
    }
}

fn repositoryRoot() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn samplePage() -> Value {
    json!({
        "items": [
            {"file": {"__gmAsset": "pochita", "part": "thumbnail"}, "x": 150, "y": 40, "size": 30, "rotation": 12, "caption": "김입덕"},
            {"file": {"__gmAsset": "2026_11_24_08_15", "part": "model"}, "removed": true},
        ],
        "diaryLayout": [{"source": "theater", "x": 20, "y": 30, "size": 5, "caption": "극장", "tape": "mint"}],
    })
}

macro_rules! startServer {
    () => {
        match TestServer::start().await {
            Some(server) => server,
            None => return,
        }
    };
}

#[tokio::test]
async fn requestRulesAndMembersOnlyGate() {
    let server = startServer!();
    let member = server.createMember("하나").await;

    let reply = server.get("/api/collectors/publication", &member).await;
    assert_eq!(reply.status, StatusCode::OK);
    assert_eq!(reply.json(), json!({"page": null}));
    assert_eq!(reply.header("cache-control"), "no-store");
    assert_eq!(reply.header("referrer-policy"), "no-referrer");
    assert_eq!(reply.header("x-content-type-options"), "nosniff");
    assert_eq!(reply.header("x-frame-options"), "SAMEORIGIN");
    let health = server.send("GET", "/api/health", None, None).await;
    assert_eq!((health.header("x-frame-options").as_str(), health.header("cache-control").as_str()), ("SAMEORIGIN", ""));

    let foreign = server.sendRaw("POST", "/api/collectors/publication", Some(&member.token), "https://evil.example", b"{\"page\":null}".to_vec()).await;
    assert_eq!((foreign.status, foreign.detail().as_str()), (StatusCode::FORBIDDEN, "다른 사이트에서 보낸 요청은 허용되지 않습니다."));
    assert_eq!(foreign.header("x-content-type-options"), "nosniff");
    let sameHost = server.sendRaw("POST", "/api/collectors/publication", Some(&member.token), "http://api.test", b"{\"page\":null}".to_vec()).await;
    assert_eq!(sameHost.status, StatusCode::OK);
    let foreignRead = server.sendRaw("GET", "/api/collectors/publication", Some(&member.token), "https://evil.example", Vec::new()).await;
    assert_eq!(foreignRead.status, StatusCode::OK);

    let visitor = server.send("POST", "/auth/guest", None, None).await.json()["token"].as_str().unwrap().to_owned();
    let refused = server.send("GET", "/api/collectors/friends", Some(&visitor), None).await;
    assert_eq!((refused.status, refused.detail().as_str()), (StatusCode::FORBIDDEN, COLLECTORS_ONLY));
    let refused = server.send("POST", "/api/nearby/start", Some(&visitor), Some(json!({"consent": true, "radar": true}))).await;
    assert_eq!((refused.status, refused.detail().as_str()), (StatusCode::FORBIDDEN, RADAR_ONLY));
    let refused = server.send("GET", "/api/nearby/collectors", Some(&visitor), None).await;
    assert_eq!(refused.detail(), COLLECTORS_ONLY);
    assert_eq!(server.send("GET", "/api/collectors/visits", None, None).await.status, StatusCode::UNAUTHORIZED);
    let unfinished = server.insertMember("미완료", false).await;
    assert_eq!(server.get("/api/collectors/visits", &unfinished).await.status, StatusCode::PRECONDITION_REQUIRED);
    server.stop().await;
}

#[tokio::test]
async fn publicationFreezesOnePageAndServesItsPictures() {
    let server = startServer!();
    let owner = server.createMember("수집가").await;
    let missing = server.post("/api/collectors/publication", &owner, json!({"page": "page:7"})).await;
    assert_eq!((missing.status, missing.detail().as_str()), (StatusCode::NOT_FOUND, "편집 화면에서 장을 먼저 게시해 주세요."));
    let cover = server.post("/api/collectors/publication", &owner, json!({"page": "diary-cover"})).await;
    assert_eq!(cover.status, StatusCode::UNPROCESSABLE_ENTITY);
    server.savePage(&owner, "page:2", json!({"items": [], "diaryLayout": [{"source": "nowhere"}]})).await;
    let empty = server.post("/api/collectors/publication", &owner, json!({"page": "page:2"})).await;
    assert_eq!((empty.status, empty.detail().as_str()), (StatusCode::UNPROCESSABLE_ENTITY, "공개할 사진이나 스티커가 있는 장을 선택해 주세요."));

    let published = server.publishSamplePage(&owner, "story:chiikawa").await;
    assert_eq!((published.status, published.json()), (StatusCode::OK, json!({"page": "story:chiikawa"})));
    assert_eq!(server.get("/api/collectors/publication", &owner).await.json()["page"], "story:chiikawa");

    let diary = server.get(&format!("/api/collectors/diaries/{}", owner.publicId), &owner).await.json();
    assert_eq!((diary["self"].clone(), diary["state"].clone(), diary["friendship"].clone()), (json!(true), json!("available"), Value::Null));
    assert_eq!((diary["name"].as_str(), diary["title"].as_str()), (Some("수집가"), Some("나의 수집 다이어리")));
    let rows = diary["rows"].as_array().unwrap();
    assert_eq!(rows.len(), 2, "the removed sticker is left out");
    assert_eq!((rows[0]["kind"].as_str(), rows[0]["x"].clone(), rows[0]["rotation"].clone()), (Some("sticker"), json!(100), json!(12)));
    assert_eq!((rows[1]["kind"].as_str(), rows[1]["size"].clone(), rows[1]["caption"].as_str()), (Some("photo"), json!(10), Some("극장")));
    assert_eq!(rows[1]["tape"], "mint");
    assert!(rows[0].get("media").is_none());
    let revision = diary["revision"].as_str().unwrap().to_owned();
    assert_eq!(rows[1]["image_path"], format!("/api/collectors/diaries/{}/image/1?revision={revision}", owner.publicId));

    let sticker = server.get(rows[0]["image_path"].as_str().unwrap(), &owner).await;
    assert_eq!((sticker.status, sticker.header("content-type").as_str()), (StatusCode::OK, "image/png"));
    assert_eq!(sticker.header("cache-control"), "no-store");
    let photo = server.get(rows[1]["image_path"].as_str().unwrap(), &owner).await;
    assert_eq!((photo.status, photo.header("content-type").as_str()), (StatusCode::OK, "image/jpeg"));
    assert_eq!(photo.bytes.as_ref(), std::fs::read(repositoryRoot().join("frontend/assets/samples/theater.jpg")).unwrap());
    let stale = server.get(&format!("/api/collectors/diaries/{}/image/0?revision={}", owner.publicId, Uuid::new_v4()), &owner).await;
    assert_eq!(stale.status, StatusCode::NOT_FOUND);
    let outOfRange = server.get(&format!("/api/collectors/diaries/{}/image/2?revision={revision}", owner.publicId), &owner).await;
    assert_eq!(outOfRange.status, StatusCode::NOT_FOUND);

    let book = server.post("/api/notebook/books", &owner, json!({"title": "두 번째"})).await.json();
    let secondKey = format!("book:{}:page:1", book["id"].as_str().unwrap());
    assert_eq!(server.publishSamplePage(&owner, &secondKey).await.json()["page"], secondKey);
    let (activeShares,): (i64,) = sqlx::query_as("SELECT count(*) FROM diary_shares WHERE on_radar OR to_friends")
        .fetch_one(server.pool()).await.unwrap();
    assert_eq!(activeShares, 1, "publishing one diary withdraws the other");
    let diary = server.get(&format!("/api/collectors/diaries/{}", owner.publicId), &owner).await.json();
    assert_eq!(diary["title"], "두 번째");
    assert_ne!(diary["revision"].as_str(), Some(revision.as_str()));

    let withdrawn = server.post("/api/collectors/publication", &owner, json!({"page": null})).await;
    assert_eq!(withdrawn.json(), json!({"page": null}));
    assert_eq!(server.get("/api/collectors/publication", &owner).await.json()["page"], Value::Null);
    let gone = server.get(&format!("/api/collectors/diaries/{}", owner.publicId), &owner).await;
    assert_eq!((gone.status, gone.detail().as_str()), (StatusCode::NOT_FOUND, UNAVAILABLE));
    server.stop().await;
}

#[tokio::test]
async fn diariesAreVisibleToFriendsAndNearbyCollectorsOnly() {
    let server = startServer!();
    let (owner, stranger, faraway) = (server.createMember("주인").await, server.createMember("이웃").await, server.createMember("먼곳").await);
    server.publishSamplePage(&owner, "story:chiikawa").await;
    let diaryPath = format!("/api/collectors/diaries/{}", owner.publicId);

    let hidden = server.get(&diaryPath, &stranger).await;
    assert_eq!((hidden.status, hidden.detail().as_str()), (StatusCode::NOT_FOUND, UNAVAILABLE));
    let unknown = server.get(&format!("/api/collectors/diaries/{}", Uuid::new_v4()), &stranger).await;
    assert_eq!((unknown.status, unknown.detail().as_str()), (StatusCode::NOT_FOUND, "수집가를 찾을 수 없어요."));
    assert_eq!(server.get("/api/collectors/diaries/not-a-uuid", &stranger).await.status, StatusCode::UNPROCESSABLE_ENTITY);

    server.shareAt(&owner, CITY_HALL).await;
    let strangerLease = server.shareAt(&stranger, EAST_264_METERS).await;
    server.shareAt(&faraway, FAR_AWAY).await;
    let nearbyCards = server.get("/api/nearby/collectors", &stranger).await;
    assert_eq!(nearbyCards.header("cache-control"), "no-store");
    let card = &nearbyCards.json()[0];
    assert_eq!((card["id"].as_str(), card["name"].as_str(), card["title"].as_str()), (Some(owner.publicId.as_str()), Some("주인"), Some("나의 수집 다이어리")));
    assert!(card["reader_id"].as_str().unwrap().starts_with("share-"), "each radar card opens its own diary");
    assert_eq!(server.get("/api/nearby/collectors", &faraway).await.json(), json!([]));
    assert_eq!(server.get(&diaryPath, &faraway).await.status, StatusCode::NOT_FOUND);

    let visible = server.get(&diaryPath, &stranger).await;
    assert_eq!(visible.status, StatusCode::OK, "{}", visible.detail());
    assert_eq!((visible.json()["self"].clone(), visible.json()["state"].clone()), (json!(false), json!("available")));
    let visits = server.get("/api/collectors/visits", &stranger).await.json();
    assert_eq!((visits[0]["id"].as_str(), visits[0]["name"].as_str(), visits[0]["available"].clone()), (Some(owner.publicId.as_str()), Some("주인"), json!(true)));
    assert!(visits[0]["visited_at"].as_str().unwrap().ends_with("+00:00"));
    assert_eq!(server.get("/api/collectors/visits", &owner).await.json(), json!([]), "opening your own diary is not a visit");

    let requested = server.post(&format!("/api/collectors/friends/{}/request", owner.publicId), &stranger, json!({})).await.json();
    assert_eq!(requested["state"], "sent");
    let thread = requested["id"].as_str().unwrap().to_owned();
    let again = server.post(&format!("/api/collectors/friends/{}/request", owner.publicId), &stranger, json!({})).await.json();
    assert_eq!(again, json!({"id": thread, "state": "sent"}));
    let ownerFriends = server.get("/api/collectors/friends", &owner).await.json();
    assert_eq!(ownerFriends, json!([{"id": stranger.publicId, "name": "이웃", "thread": thread, "state": "received", "published": false, "diaries": []}]));
    let selfRequest = server.post(&format!("/api/collectors/friends/{}/request", owner.publicId), &owner, json!({})).await;
    assert_eq!(selfRequest.status, StatusCode::UNPROCESSABLE_ENTITY);
    let notMine = server.post(&format!("/api/collectors/friends/{thread}/respond"), &stranger, json!({"accept": true})).await;
    assert_eq!((notMine.status, notMine.detail().as_str()), (StatusCode::NOT_FOUND, "처리할 친구 요청을 찾을 수 없어요."));
    let accepted = server.post(&format!("/api/collectors/friends/{thread}/respond"), &owner, json!({"accept": true})).await;
    assert_eq!(accepted.json(), json!({"state": "accepted"}));

    let stopped = server.post("/api/nearby/stop", &stranger, json!({"lease": strangerLease})).await;
    assert_eq!(stopped.json(), json!({"stopped": true}));
    let asFriend = server.get(&diaryPath, &stranger).await.json();
    assert_eq!((asFriend["state"].as_str(), asFriend["friendship"].as_str()), (Some("accepted"), Some(thread.as_str())));
    let strangerFriends = server.get("/api/collectors/friends", &stranger).await.json();
    assert_eq!((strangerFriends[0]["state"].as_str(), strangerFriends[0]["published"].clone()), (Some("accepted"), json!(true)));
    server.stop().await;
}

#[tokio::test]
async fn friendRequestsCanBeClosedAndAreLimitedPerDay() {
    let server = startServer!();
    let (owner, visitor) = (server.createMember("주인").await, server.createMember("손님").await);
    server.publishSamplePage(&owner, "story:chiikawa").await;
    server.shareAt(&owner, CITY_HALL).await;
    server.shareAt(&visitor, EAST_264_METERS).await;
    let requestPath = format!("/api/collectors/friends/{}/request", owner.publicId);
    let thread = server.post(&requestPath, &visitor, json!({})).await.json()["id"].as_str().unwrap().to_owned();
    let declined = server.post(&format!("/api/collectors/friends/{thread}/respond"), &owner, json!({"accept": false})).await;
    assert_eq!(declined.json(), json!({"state": "closed"}));
    let closed = server.post(&requestPath, &visitor, json!({})).await;
    assert_eq!((closed.status, closed.detail().as_str()), (StatusCode::CONFLICT, "이 수집가에게 다시 요청할 수 없어요."));
    assert_eq!(server.get("/api/collectors/friends", &owner).await.json(), json!([]));

    let busy = server.createMember("바쁜").await;
    server.shareAt(&busy, EAST_264_METERS).await;
    for index in 0..20 {
        let other = server.createMember(&format!("상대{index}")).await;
        let (userA, userB) = (busy.userId.min(other.userId), busy.userId.max(other.userId));
        sqlx::query("INSERT INTO friendships(user_a, user_b, requested_by, status) VALUES($1, $2, $3, 'pending')")
            .bind(userA).bind(userB).bind(busy.userId).execute(server.pool()).await.unwrap();
    }
    let limited = server.post(&requestPath, &busy, json!({})).await;
    assert_eq!((limited.status, limited.detail().as_str()), (StatusCode::TOO_MANY_REQUESTS, "오늘 친구 요청 횟수를 모두 사용했어요."));
    server.stop().await;
}

#[tokio::test]
async fn guestbookNotesBelongToOneDiary() {
    let server = startServer!();
    let (owner, friend) = (server.createMember("주인").await, server.createMember("친구").await);
    server.makeFriends(&owner, &friend).await;
    server.publishSamplePage(&owner, "story:chiikawa").await;
    let guestbookPath = format!("/api/collectors/diaries/{}/guestbook", owner.publicId);

    let written = server.post(&guestbookPath, &friend, json!({"note": "  잘 보고 가요  "})).await;
    assert_eq!(written.status, StatusCode::OK, "{}", written.detail());
    assert_eq!(written.json(), json!({
        "entries": [{"author_id": friend.publicId, "name": "친구", "note": "잘 보고 가요", "own": true, "diary_title": "나의 수집 다이어리"}],
        "own_note": "잘 보고 가요",
    }));
    let own = server.post(&guestbookPath, &owner, json!({"note": "나도"})).await;
    assert_eq!((own.status, own.detail().as_str()), (StatusCode::UNPROCESSABLE_ENTITY, "내 방명록에는 방문 글을 남길 수 없어요."));
    let tooLong = server.post(&guestbookPath, &friend, json!({"note": "가".repeat(301)})).await;
    assert_eq!(tooLong.status, StatusCode::UNPROCESSABLE_ENTITY);
    let ownerView = server.get(&guestbookPath, &owner).await.json();
    assert_eq!((ownerView["entries"][0]["own"].clone(), ownerView["own_note"].clone()), (json!(false), json!("")));

    let book = server.post("/api/notebook/books", &owner, json!({"title": "여행"})).await.json();
    server.publishSamplePage(&owner, &format!("book:{}:page:1", book["id"].as_str().unwrap())).await;
    assert_eq!(server.get(&guestbookPath, &friend).await.json(), json!({"entries": [], "own_note": ""}), "another diary has its own guestbook");
    server.post(&guestbookPath, &friend, json!({"note": "여행 일기 좋아요"})).await;
    let allNotes = server.get("/api/collectors/guestbook", &owner).await.json();
    let titles: Vec<&str> = allNotes["entries"].as_array().unwrap().iter().map(|entry| entry["diary_title"].as_str().unwrap()).collect();
    assert_eq!((titles, allNotes["own_note"].clone()), (vec!["여행", "나의 수집 다이어리"], json!("")));

    let removed = server.post(&guestbookPath, &friend, json!({"note": "   "})).await.json();
    assert_eq!(removed, json!({"entries": [], "own_note": ""}));
    assert_eq!(server.get("/api/collectors/guestbook", &owner).await.json()["entries"].as_array().unwrap().len(), 1);
    server.stop().await;
}

#[tokio::test]
async fn messagesArePagedLimitedAndCheckThePublication() {
    let server = startServer!();
    let (owner, friend, stranger) = (server.createMember("주인").await, server.createMember("친구").await, server.createMember("남").await);
    let thread = server.makeFriends(&owner, &friend).await;
    sqlx::query("INSERT INTO sticker_goods(sticker_id, user_id, match_method, snapshot) VALUES('pochita', $1, 'manual', $2)")
        .bind(owner.userId).bind(json!({"title": "  포치타 인형  "})).execute(server.pool()).await.unwrap();
    server.publishSamplePage(&owner, "story:chiikawa").await;
    let diary = server.get(&format!("/api/collectors/diaries/{}", owner.publicId), &friend).await.json();
    assert_eq!((diary["rows"][0]["goods_title"].as_str(), diary["rows"][1]["goods_title"].clone()), (Some("포치타 인형"), Value::Null));
    let revision = diary["revision"].as_str().unwrap().to_owned();
    let messagesPath = format!("/api/collectors/messages/{thread}");

    let question = Uuid::new_v4().to_string();
    let asked = server.post(&messagesPath, &friend, json!({"id": question, "text": " 어디서 샀어요? ", "goods_slot": 0, "publication": revision})).await;
    assert_eq!(asked.json(), json!({"sent": true}));
    let retried = server.post(&messagesPath, &friend, json!({"id": question, "text": "어디서 샀어요?"})).await;
    assert_eq!(retried.json(), json!({"sent": true}));
    let stale = server.post(&messagesPath, &friend, json!({"id": Uuid::new_v4(), "text": "이거요", "goods_slot": 0, "publication": Uuid::new_v4()})).await;
    assert_eq!((stale.status, stale.detail().as_str()), (StatusCode::CONFLICT, "공개 장이 바뀌었어요. 다이어리에서 굿즈를 다시 선택해 주세요."));
    let noGoods = server.post(&messagesPath, &friend, json!({"id": Uuid::new_v4(), "text": "사진은요?", "goods_slot": 1, "publication": revision})).await;
    assert_eq!((noGoods.status, noGoods.detail().as_str()), (StatusCode::UNPROCESSABLE_ENTITY, "연결된 상품 정보를 찾지 못했어요."));
    let taken = server.post(&messagesPath, &owner, json!({"id": question, "text": "같은 id"})).await;
    assert_eq!((taken.status, taken.detail().as_str()), (StatusCode::CONFLICT, "메시지를 다시 작성해 주세요."));
    assert_eq!(server.post(&messagesPath, &friend, json!({"id": Uuid::new_v4(), "text": "   "})).await.status, StatusCode::UNPROCESSABLE_ENTITY);
    let outsider = server.get(&messagesPath, &stranger).await;
    assert_eq!((outsider.status, outsider.detail().as_str()), (StatusCode::NOT_FOUND, "친구와의 대화만 열 수 있어요."));

    let page = server.get(&messagesPath, &owner).await.json();
    assert_eq!(page["has_more"], false);
    assert_eq!(page["messages"][0]["text"], "어디서 샀어요?");
    assert_eq!((page["messages"][0]["own"].clone(), page["messages"][0]["goods_title"].clone()), (json!(false), json!("포치타 인형")));
    let ownView = server.get(&messagesPath, &friend).await.json();
    assert_eq!((ownView["messages"].as_array().unwrap().len(), ownView["messages"][0]["own"].clone()), (1, json!(true)));

    sqlx::query(
        "INSERT INTO messages(id, friendship_id, sender_id, body, sent_at)
         SELECT gen_random_uuid(), $1, $2, 'old ' || n, now() - interval '1 hour' + n * interval '1 second'
         FROM generate_series(1, 60) n",
    )
    .bind(Uuid::parse_str(&thread).unwrap()).bind(owner.userId).execute(server.pool()).await.unwrap();
    let newest = server.get(&messagesPath, &friend).await.json();
    let newestMessages = newest["messages"].as_array().unwrap();
    assert_eq!((newest["has_more"].clone(), newestMessages.len()), (json!(true), 50));
    assert_eq!((newestMessages[0]["text"].as_str(), newestMessages[49]["text"].as_str()), (Some("old 12"), Some("어디서 샀어요?")));
    let oldestShown = newestMessages[0]["id"].as_str().unwrap();
    let older = server.get(&format!("{messagesPath}?before={oldestShown}"), &friend).await.json();
    let olderMessages = older["messages"].as_array().unwrap();
    assert_eq!((older["has_more"].clone(), olderMessages.len(), olderMessages[0]["text"].as_str()), (json!(false), 11, Some("old 1")));
    let unknownCursor = server.get(&format!("{messagesPath}?before={}", Uuid::new_v4()), &friend).await;
    assert_eq!((unknownCursor.status, unknownCursor.detail().as_str()), (StatusCode::NOT_FOUND, "이전 대화를 찾을 수 없어요."));

    for index in 0..14 {
        let sent = server.post(&messagesPath, &friend, json!({"id": Uuid::new_v4(), "text": format!("빠른 {index}")})).await;
        assert_eq!(sent.status, StatusCode::OK, "message {index}: {}", sent.detail());
    }
    let limited = server.post(&messagesPath, &friend, json!({"id": Uuid::new_v4(), "text": "하나 더"})).await;
    assert_eq!((limited.status, limited.detail().as_str()), (StatusCode::TOO_MANY_REQUESTS, "메시지를 잠시 후 다시 보내 주세요."));
    server.stop().await;
}

#[tokio::test]
async fn radarSharesOnlyBandsAndDirections() {
    let server = startServer!();
    let (here, east) = (server.createMember("여기").await, server.createMember("동쪽").await);

    let started = server.post("/api/nearby/start", &here, json!({"consent": true, "radar": true, "duration": 900})).await;
    assert_eq!(started.header("cache-control"), "no-store");
    let started = started.json();
    assert_eq!((started["duration_seconds"].clone(), started["ttl_seconds"].clone()), (json!(900), json!(90)));
    let lease = started["lease"].as_str().unwrap().to_owned();
    assert_eq!(lease.len(), 32);
    let again = server.post("/api/nearby/start", &here, json!({"consent": true, "radar": true, "duration": 900})).await;
    assert_eq!((again.status, again.detail().as_str()), (StatusCode::TOO_MANY_REQUESTS, "잠시 후 다시 켜 주세요."));
    let noConsent = server.post("/api/nearby/start", &east, json!({"consent": false, "radar": true})).await;
    assert_eq!((noConsent.status, noConsent.detail().as_str()), (StatusCode::BAD_REQUEST, "위치 공유 동의가 필요해요."));
    let badDuration = server.post("/api/nearby/start", &east, json!({"consent": true, "radar": true, "duration": 60})).await;
    assert_eq!((badDuration.status, badDuration.detail().as_str()), (StatusCode::UNPROCESSABLE_ENTITY, "공유 시간을 다시 선택해 주세요."));

    let badLease = server.updateRadar(&here, &"x".repeat(32), CITY_HALL).await;
    assert_eq!((badLease.status, badLease.detail().as_str()), (StatusCode::CONFLICT, "위치 공유가 끝났어요. 다시 켜 주세요."));
    let outOfRange = server.post("/api/nearby/update", &here, json!({"lease": lease, "latitude": 95.123456, "longitude": 1, "accuracy": 10})).await;
    assert_eq!((outOfRange.status, outOfRange.detail().as_str()), (StatusCode::UNPROCESSABLE_ENTITY, LOCATION_INVALID));
    assert!(!String::from_utf8_lossy(&outOfRange.bytes).contains("95.123456"));
    let extraField = server.post("/api/nearby/update", &here, json!({"lease": lease, "latitude": 1, "longitude": 1, "accuracy": 10, "x": 1})).await;
    assert_eq!(extraField.status, StatusCode::UNPROCESSABLE_ENTITY);
    let oversized = server.sendRaw("POST", "/api/nearby/update", Some(&here.token), APP_ORIGIN, vec![b' '; 1025]).await;
    assert_eq!((oversized.status, oversized.detail().as_str()), (StatusCode::PAYLOAD_TOO_LARGE, "요청 크기를 확인해 주세요."));

    let alone = server.updateRadar(&here, &lease, (37.56649, 126.97801)).await.json();
    assert_eq!((alone["nearby"].clone(), alone["notify"].clone(), alone["count"].clone(), alone["clusters"].clone()), (json!(false), json!(false), json!(0), json!([])));
    assert!((899..=900).contains(&alone["remaining_seconds"].as_i64().unwrap()));
    let (latitude,): (f64,) = sqlx::query_as("SELECT latitude::float8 FROM presence WHERE user_id = $1").bind(here.userId).fetch_one(server.pool()).await.unwrap();
    assert_eq!(latitude, 37.566, "positions are stored rounded");
    let tooSoon = server.updateRadar(&here, &lease, CITY_HALL).await;
    assert_eq!((tooSoon.status, tooSoon.detail().as_str()), (StatusCode::TOO_MANY_REQUESTS, "위치는 30초마다 확인해 주세요."));

    let eastLease = server.startRadar(&east, 0).await;
    let seen = server.updateRadar(&east, &eastLease, EAST_264_METERS).await.json();
    assert_eq!(seen, json!({"nearby": true, "notify": true, "remaining_seconds": null, "count": 1,
        "clusters": [{"band": 0, "direction": 6, "count": 1}]}));
    sqlx::query("UPDATE presence SET last_update_at = now() - interval '30 seconds'").execute(server.pool()).await.unwrap();
    let cooled = server.updateRadar(&east, &eastLease, EAST_264_METERS).await.json();
    assert_eq!((cooled["nearby"].clone(), cooled["notify"].clone()), (json!(true), json!(false)), "one alert per 10 minutes");

    let first = server.post("/api/nearby/watch", &here, json!({"lease": lease})).await.json();
    assert_eq!(first["clusters"], json!([{"band": 0, "direction": 2, "count": 1}]));
    assert_eq!(first["nearby"], true);
    let revision = first["revision"].as_str().unwrap().to_owned();
    let unchanged = server.post("/api/nearby/watch", &here, json!({"lease": lease, "revision": revision})).await.json();
    assert_eq!(unchanged, json!({"revision": revision}), "an unchanged radar waits and answers with the same revision");
    server.post("/api/nearby/stop", &east, json!({"lease": eastLease})).await;
    let changed = server.post("/api/nearby/watch", &here, json!({"lease": lease, "revision": revision})).await.json();
    assert_eq!((changed["nearby"].clone(), changed["clusters"].clone()), (json!(false), json!([])));
    assert_ne!(changed["revision"].as_str(), Some(revision.as_str()));
    let badRevision = server.post("/api/nearby/watch", &here, json!({"lease": lease, "revision": "ABC"})).await;
    assert_eq!(badRevision.status, StatusCode::UNPROCESSABLE_ENTITY);

    sqlx::query("UPDATE presence SET expires_at = now() - interval '1 second' WHERE user_id = $1").bind(here.userId).execute(server.pool()).await.unwrap();
    assert_eq!(deleteExpiredPresence(&server.appState).await.unwrap(), 1);
    let expired = server.post("/api/nearby/watch", &here, json!({"lease": lease})).await;
    assert_eq!(expired.status, StatusCode::CONFLICT);

    stopPresence(&server.appState, here.userId).await.unwrap();
    let (marks,): (i64,) = sqlx::query_as("SELECT count(*) FROM presence_marks WHERE user_id = $1").bind(here.userId).fetch_one(server.pool()).await.unwrap();
    assert_eq!(marks, 0);
    assert_eq!(server.startRadar(&here, 1800).await.len(), 32, "after stopPresence sharing can start again at once");
    let foreign = server.sendRaw("POST", "/api/nearby/stop", Some(&here.token), "https://evil.example", b"{}".to_vec()).await;
    assert_eq!(foreign.status, StatusCode::FORBIDDEN);
    server.stop().await;
}

#[tokio::test]
async fn browseSharingIsIndependentOfRadarAndEnforcesItsAudience() {
    let server = startServer!();
    let owner = server.createMember("주인").await;
    let viewer = server.createMember("방문자").await;
    let visitor = server.send("POST", "/auth/guest", None, None).await.json()["token"].as_str().unwrap().to_owned();
    let browse = "/api/collectors/browse";
    let publication = "/api/collectors/publication";
    assert_eq!(server.send("GET", browse, Some(&visitor), None).await.status, StatusCode::FORBIDDEN);

    server.publishSamplePage(&owner, "story:chiikawa").await;
    let radarPath = format!("/api/collectors/diaries/{}", owner.publicId);
    let radarRevision = server.get(&radarPath, &owner).await.json()["revision"].clone();
    let listed = server.post(browse, &owner, json!({"page": "story:chiikawa"})).await;
    assert_eq!(listed.status, StatusCode::OK, "{}", listed.detail());
    assert_eq!(listed.json()[0]["own"], true);
    let readerId = listed.json()[0]["reader_id"].as_str().unwrap().to_owned();
    let readerPath = format!("/api/collectors/diaries/{readerId}");
    let guestbook = format!("{readerPath}/guestbook");
    let withdraw = format!("{browse}/{}/withdraw", readerId.strip_prefix("browse-").unwrap());

    assert_eq!(server.get(browse, &viewer).await.json()[0]["reader_id"], readerId);
    assert_eq!(server.get(&radarPath, &viewer).await.status, StatusCode::NOT_FOUND);
    let diary = server.get(&readerPath, &viewer).await.json();
    let image = diary["rows"][0]["image_path"].as_str().unwrap();
    assert_eq!(server.get(image, &viewer).await.status, StatusCode::OK);
    assert_ne!(diary["revision"], radarRevision);
    assert_eq!(server.send("GET", image, Some(&visitor), None).await.status, StatusCode::FORBIDDEN);
    assert_eq!(server.get("/api/collectors/visits", &viewer).await.json()[0]["reader_id"], readerId);
    assert_eq!(server.post(&guestbook, &viewer, json!({"note": "공개 인사"})).await.json()["own_note"], "공개 인사");
    let profilePath = format!("/api/collectors/profiles/{}", viewer.publicId);
    let ownerNotes = server.get(&guestbook, &owner).await.json();
    assert_eq!(ownerNotes["entries"][0]["author_id"], viewer.publicId);
    assert_eq!(ownerNotes["entries"][0]["name"], "방문자");
    let profile = server.get(&profilePath, &owner).await.json();
    assert_eq!(profile["name"], "방문자");
    assert_eq!(profile["diaries"], json!([]));
    assert_eq!(server.send("GET", &profilePath, Some(&visitor), None).await.status, StatusCode::FORBIDDEN);
    let ownerProfile = server.get(&format!("/api/collectors/profiles/{}", owner.publicId), &viewer).await.json();
    assert_eq!(ownerProfile["diaries"][0]["reader_id"], readerId);
    let request = server.post(&format!("/api/collectors/friends/{readerId}/request"), &viewer, json!({})).await;
    assert_eq!(request.json()["state"], "sent");
    let thread = request.json()["id"].as_str().unwrap().to_owned();
    assert_eq!(server.post(&format!("/api/collectors/friends/{thread}/respond"), &owner, json!({"accept": true})).await.status, StatusCode::OK);

    let second = server.post("/api/notebook/books", &owner, json!({"title": "두 번째 공개 다이어리"})).await.json();
    let secondBook = second["id"].as_str().unwrap();
    let published = server.post(browse, &owner, json!({"book": secondBook})).await.json();
    let secondReader = published.as_array().unwrap().iter().find(|entry| entry["reader_id"] != readerId).unwrap()["reader_id"].as_str().unwrap();
    assert_eq!(server.get(&format!("/api/collectors/diaries/{secondReader}"), &viewer).await.status, StatusCode::OK);
    let visits = server.get("/api/collectors/visits", &viewer).await.json();
    assert_eq!(visits.as_array().unwrap().len(), 2);
    assert_eq!(visits[0]["reader_id"], secondReader);
    assert_eq!(visits[0]["title"], "두 번째 공개 다이어리");
    assert_eq!(visits[1]["reader_id"], readerId);
    assert_eq!(server.get(&format!("{radarPath}/guestbook"), &owner).await.json()["entries"], json!([]));
    let secondWithdraw = format!("{browse}/{}/withdraw", secondReader.strip_prefix("browse-").unwrap());
    assert_eq!(server.post(&secondWithdraw, &owner, json!({})).await.status, StatusCode::OK);
    let visits = server.get("/api/collectors/visits", &viewer).await.json();
    assert_eq!(visits[0]["available"], false);
    assert!(visits[0]["reader_id"].is_null());

    assert_eq!(server.post(publication, &owner, json!({"page": null})).await.status, StatusCode::OK);
    let friends = server.get("/api/collectors/friends", &viewer).await.json();
    assert_eq!(friends[0]["state"], "accepted");
    assert_eq!(friends[0]["published"], true);
    assert_eq!(friends[0]["reader_id"], readerId);
    assert_eq!(server.get(&readerPath, &viewer).await.json()["revision"], diary["revision"]);
    assert_eq!(server.post(&withdraw, &viewer, json!({})).await.status, StatusCode::OK);
    assert_eq!(server.get(&readerPath, &viewer).await.status, StatusCode::OK);
    assert_eq!(server.post(&withdraw, &owner, json!({})).await.json(), json!([]));
    assert_eq!(server.get(&readerPath, &viewer).await.status, StatusCode::NOT_FOUND);
    assert_eq!(server.get(image, &viewer).await.status, StatusCode::NOT_FOUND);
    assert_eq!(server.get(&guestbook, &viewer).await.status, StatusCode::NOT_FOUND);
    server.stop().await;
}

#[tokio::test]
async fn browsingSharesEverySavedPageAndKeepsARevisionScopedSnapshot() {
    let server = startServer!();
    let owner = server.createMember("주인").await;
    let visitor = server.createMember("독자").await;
    let browse = "/api/collectors/browse";
    server.savePage(&owner, "story:chiikawa", samplePage()).await;
    server.savePage(&owner, "page:2", json!({"items": [], "diaryLayout": [], "paperStyle": {"color": "mint"}})).await;
    server.savePage(&owner, "page:3", samplePage()).await;
    let published = server.post(browse, &owner, json!({"book": ""})).await;
    assert_eq!(published.status, StatusCode::OK, "{}", published.detail());
    let card = published.json()[0].clone();
    let reader = format!("/api/collectors/diaries/{}", card["reader_id"].as_str().unwrap());
    let book = server.get(&reader, &visitor).await.json();
    assert_eq!(book["pages"].as_array().unwrap().len(), 3);
    assert_eq!(book["pages"][1]["rows"], json!([]));
    assert_eq!(book["pages"][1]["paper_style"]["color"], "mint");
    assert_eq!(book["pages"][2]["page"], "page:3");
    assert_eq!(book["pages"][2]["rows"][0]["slot"], 2);
    let oldImage = book["pages"][2]["rows"][0]["image_path"].as_str().unwrap();
    assert_eq!(server.get(oldImage, &visitor).await.status, StatusCode::OK);

    server.savePage(&owner, "page:3", json!({"items": [], "diaryLayout": []})).await;
    assert_eq!(server.get(&reader, &visitor).await.json()["pages"], book["pages"]);
    assert_eq!(server.post(browse, &owner, json!({"book": ""})).await.status, StatusCode::OK);
    assert_eq!(server.get(&reader, &visitor).await.json()["pages"][2]["rows"], json!([]));
    assert_eq!(server.get(oldImage, &visitor).await.status, StatusCode::NOT_FOUND);
    server.stop().await;
}

#[tokio::test]
async fn a_new_collectors_starter_diary_shares_its_sample_media() {
    let server = startServer!();
    let owner = server.createMember("새 수집가").await;
    let viewer = server.createMember("독자").await;
    let listed = server.post("/api/collectors/browse", &owner, json!({"book": ""})).await;
    assert_eq!(listed.status, StatusCode::OK);
    let reader = listed.json()[0]["reader_id"].as_str().unwrap().to_owned();
    let book = server.get(&format!("/api/collectors/diaries/{reader}"), &viewer).await.json();
    let rows = book["pages"][0]["rows"].as_array().unwrap();
    assert_eq!(rows[0]["kind"], "sticker");
    assert_eq!(rows[1]["kind"], "photo");
    for row in rows {
        assert_eq!(server.get(row["image_path"].as_str().unwrap(), &viewer).await.status, StatusCode::OK);
    }
    server.stop().await;
}

/// Each diary has its own visibility, like a social post: diary A 전체 공개
/// (radar, friends, 훔쳐보기), diary B 친구에게만, new diaries 비공개.
#[tokio::test]
async fn eachDiaryIsPrivateFriendsOnlyOrPublic() {
    let server = startServer!();
    let (owner, nearby, friend) = (server.createMember("주인").await, server.createMember("이웃").await, server.createMember("친구").await);
    server.makeFriends(&owner, &friend).await;
    server.savePage(&owner, "story:chiikawa", samplePage()).await;
    let second = server.post("/api/notebook/books", &owner, json!({"title": "두 번째"})).await.json();
    let secondBook = second["id"].as_str().unwrap().to_owned();
    server.savePage(&owner, &format!("book:{secondBook}:page:1"), samplePage()).await;

    let initial = server.get("/api/collectors/sharing", &owner).await.json();
    assert_eq!(initial, json!([
        {"book": "", "title": "나의 수집 다이어리", "visibility": "private"},
        {"book": secondBook, "title": "두 번째", "visibility": "private"},
    ]));
    server.post("/api/collectors/sharing", &owner, json!({"book": "", "visibility": "public"})).await;
    let chosen = server.post("/api/collectors/sharing", &owner, json!({"book": secondBook, "visibility": "friends"})).await.json();
    assert_eq!((chosen[0]["visibility"].as_str(), chosen[1]["visibility"].as_str()), (Some("public"), Some("friends")), "setting B keeps A");

    checkVisibilityAudiences(&server, (&owner, &nearby, &friend)).await;

    let hidden = server.post("/api/collectors/sharing", &owner, json!({"book": "", "visibility": "private"})).await.json();
    assert_eq!(hidden[0]["visibility"], "private");
    assert_eq!(server.get("/api/collectors/browse", &nearby).await.json(), json!([]));
    assert_eq!(server.get("/api/nearby/collectors", &nearby).await.json(), json!([]));
    let friendList = server.get("/api/collectors/friends", &friend).await.json();
    assert_eq!(friendList[0]["diaries"].as_array().unwrap().len(), 1, "B stays friends-only");
    let unknown = server.post("/api/collectors/sharing", &owner, json!({"book": "", "visibility": "everyone"})).await;
    assert_eq!(unknown.status, StatusCode::UNPROCESSABLE_ENTITY);
    let notMine = server.post("/api/collectors/sharing", &nearby, json!({"book": secondBook, "visibility": "public"})).await;
    assert_eq!(notMine.status, StatusCode::NOT_FOUND);
    let refreshed = server.post("/api/collectors/sharing/refresh", &owner, json!({"book": secondBook})).await.json();
    assert_eq!(refreshed, json!({"refreshed": true}));
    server.stop().await;
}

/// A nearby stranger sees only the public diary (radar and 훔쳐보기); the
/// friend sees both, and the friends-only diary stays closed to strangers.
async fn checkVisibilityAudiences(server: &TestServer, (owner, nearby, friend): (&Collector, &Collector, &Collector)) {
    server.shareAt(owner, CITY_HALL).await;
    server.shareAt(nearby, EAST_264_METERS).await;
    let cards = server.get("/api/nearby/collectors", nearby).await.json();
    assert_eq!((cards.as_array().unwrap().len(), cards[0]["title"].as_str()), (1, Some("나의 수집 다이어리")));
    let browse = server.get("/api/collectors/browse", nearby).await.json();
    assert_eq!((browse.as_array().unwrap().len(), browse[0]["title"].as_str()), (1, Some("나의 수집 다이어리")));
    let radarDiary = cards[0]["reader_id"].as_str().unwrap().to_owned();
    assert_eq!(server.get(&format!("/api/collectors/diaries/{radarDiary}"), nearby).await.status, StatusCode::OK);

    let friendList = server.get("/api/collectors/friends", friend).await.json();
    let diaries = friendList[0]["diaries"].as_array().unwrap().clone();
    assert_eq!(diaries.len(), 2, "a public diary is also shown to friends");
    let friendsOnly = diaries.iter().find(|diary| diary["title"] == "두 번째").unwrap()["reader_id"].as_str().unwrap().to_owned();
    assert_eq!(server.get(&format!("/api/collectors/diaries/{friendsOnly}"), friend).await.status, StatusCode::OK);
    assert_eq!(server.get(&format!("/api/collectors/diaries/{friendsOnly}"), nearby).await.status, StatusCode::NOT_FOUND);
}
