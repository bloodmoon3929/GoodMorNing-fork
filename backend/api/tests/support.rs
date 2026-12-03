//! Shared harness of the stage 4 HTTP tests: a temporary database from
//! TEST_DATABASE_URL (tests are skipped without it), a temporary data
//! directory, a stand-in OAuth provider and a stand-in search service, both
//! on 127.0.0.1 (no real provider or search service is ever called).

#![allow(dead_code, non_snake_case)]

use std::io::Cursor;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use axum::Router;
use axum::body::{Body, Bytes};
use axum::extract::{Path as UrlPath, Query};
use axum::http::{HeaderMap, Request, StatusCode};
use axum::response::IntoResponse;
use axum::routing::{get, post};
use http_body_util::BodyExt;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use sqlx::{Connection, Executor, PgConnection, PgPool};
use tower::ServiceExt;
use uuid::Uuid;

use goodmorning_api::buildRouter;
use goodmorning_api::config::AppConfig;
use goodmorning_api::database::{applyMigrations, connectDatabase};
use goodmorning_api::service::studio_maintenance::seedSampleStickers;
use goodmorning_api::state::AppState;

pub const APP_ORIGIN: &str = "https://niraaah.github.io";
pub const POLICY: &str = "2026-11-27-v3";
pub const SEARCH_KEY: &str = "test-search-service-key";
const BOUNDARY: &str = "goodmorning-stage4-boundary";

/// What the stand-in services saw.
#[derive(Clone, Default)]
pub struct FakeRecord {
    pub revokedTokens: Arc<Mutex<Vec<String>>>,
    pub barcodeCalls: Arc<Mutex<Vec<String>>>,
    pub searchCalls: Arc<Mutex<Vec<Value>>>,
}

pub struct TestServer {
    pub router: Router,
    pub appState: AppState,
    pub fakeRecord: FakeRecord,
    adminUrl: String,
    databaseName: String,
    dataDirectory: tempfile::TempDir,
}

pub struct Reply {
    pub status: StatusCode,
    pub headers: HeaderMap,
    pub bytes: Bytes,
}

#[derive(Clone)]
pub struct Member {
    pub token: String,
    pub userId: Uuid,
    pub publicId: Uuid,
}

impl Reply {
    pub fn json(&self) -> Value {
        serde_json::from_slice(&self.bytes).unwrap_or(Value::Null)
    }

    pub fn detail(&self) -> String {
        self.json()["detail"].as_str().unwrap_or_default().to_owned()
    }

    pub fn header(&self, name: &str) -> String {
        self.headers.get(name).and_then(|value| value.to_str().ok()).unwrap_or_default().to_owned()
    }
}

impl TestServer {
    pub async fn start() -> Option<Self> {
        let adminUrl = std::env::var("TEST_DATABASE_URL").ok()?;
        let fakeRecord = FakeRecord::default();
        let fakeBase = startFakeServices(fakeRecord.clone()).await;
        let databaseName = format!("goodmorning_api_test_{}", Uuid::new_v4().simple());
        let mut admin = PgConnection::connect(&adminUrl).await.unwrap();
        admin.execute(sqlx::AssertSqlSafe(format!("CREATE DATABASE {databaseName}"))).await.unwrap();
        let (base, _) = adminUrl.rsplit_once('/').unwrap();
        let databaseUrl = format!("{base}/{databaseName}");
        let databasePool = connectDatabase(&databaseUrl).await.unwrap();
        applyMigrations(&databasePool, &repositoryRoot().join("backend/db/migrations")).await.unwrap();
        let dataDirectory = tempfile::tempdir().unwrap();
        writeSettings(dataDirectory.path());
        let mut appConfig = AppConfig::new(databaseUrl, dataDirectory.path().to_path_buf(), "integration-test-key".into());
        appConfig.pointSampleImagesAt(repositoryRoot().join("frontend/assets/samples"));
        appConfig.pointSeedProductsAt(repositoryRoot().join("backend/server/goods/barcode_products.json"));
        appConfig.pointDocsAt(repositoryRoot().join("docs"));
        appConfig.pointProvidersAt(format!("{fakeBase}/oauth"));
        appConfig.pointSearchServiceAt(format!("{fakeBase}/search-service"));
        appConfig.pointMlWorkerAt("http://127.0.0.1:9".into());
        let appState = AppState::new(databasePool, appConfig);
        seedSampleStickers(&appState).await.unwrap();
        let router = buildRouter(appState.clone());
        Some(Self { router, appState, fakeRecord, adminUrl, databaseName, dataDirectory })
    }

    pub fn pool(&self) -> &PgPool {
        self.appState.getDatabasePool()
    }

    pub fn dataPath(&self) -> &Path {
        self.dataDirectory.path()
    }

    pub async fn sendWith(&self, method: &str, path: &str, token: Option<&str>, origin: &str, contentType: &str, body: Vec<u8>) -> Reply {
        let mut request = Request::builder().method(method).uri(path).header("origin", origin).header("host", "api.test");
        if let Some(token) = token {
            request = request.header("authorization", format!("Bearer {token}"));
        }
        let request = request.header("content-type", contentType).body(Body::from(body)).unwrap();
        let response = self.router.clone().oneshot(request).await.unwrap();
        let (parts, body) = response.into_parts();
        Reply { status: parts.status, headers: parts.headers, bytes: body.collect().await.unwrap().to_bytes() }
    }

    pub async fn send(&self, method: &str, path: &str, token: Option<&str>, body: Option<Value>) -> Reply {
        let requestBody = body.map(|value| value.to_string().into_bytes()).unwrap_or_default();
        self.sendWith(method, path, token, APP_ORIGIN, "application/json", requestBody).await
    }

    pub async fn upload(&self, path: &str, token: &str, parts: &[(&str, Option<&str>, &[u8])]) -> Reply {
        let contentType = format!("multipart/form-data; boundary={BOUNDARY}");
        self.sendWith("POST", path, Some(token), APP_ORIGIN, &contentType, buildMultipart(parts)).await
    }

    pub async fn createVisitor(&self) -> String {
        let reply = self.send("POST", "/auth/guest", None, None).await;
        assert_eq!(reply.status, StatusCode::OK);
        reply.json()["token"].as_str().unwrap().to_owned()
    }

    /// A member inserted directly, with a live session (and optionally a
    /// social identity).
    pub async fn insertMember(&self, nickname: &str, profileReady: bool, identity: Option<(&str, &str)>) -> Member {
        let (userId, publicId): (Uuid, Uuid) = sqlx::query_as(
            "INSERT INTO users(kind, display_name, profile_ready, terms_version, privacy_version)
             VALUES('member', $1, $2, $3, $3) RETURNING id, public_id",
        )
        .bind(nickname).bind(profileReady).bind(POLICY)
        .fetch_one(self.pool()).await.unwrap();
        if let Some((provider, subject)) = identity {
            sqlx::query("INSERT INTO auth_identities(provider, subject, user_id) VALUES($1, $2, $3)")
                .bind(provider).bind(subject).bind(userId).execute(self.pool()).await.unwrap();
        }
        let secret = format!("{}{}", Uuid::new_v4().simple(), &Uuid::new_v4().simple().to_string()[..11]);
        let token = format!("member.{secret}");
        sqlx::query("INSERT INTO sessions(token_hash, user_id, expires_at) VALUES($1, $2, now() + interval '7 days')")
            .bind(Sha256::digest(token.as_bytes()).to_vec()).bind(userId)
            .execute(self.pool()).await.unwrap();
        Member { token, userId, publicId }
    }

    /// `start` then `complete` at the stand-in provider for `subject`.
    pub async fn loginAt(&self, provider: &str, subject: &str, visitorToken: Option<&str>) -> Reply {
        let started = self.send("POST", &format!("/auth/{provider}/start"), visitorToken, Some(json!({}))).await;
        assert_eq!(started.status, StatusCode::OK, "{}", started.detail());
        let (state, verifier) = (started.json()["state"].as_str().unwrap().to_owned(), started.json()["verifier"].as_str().unwrap().to_owned());
        let finish = json!({"state": state, "verifier": verifier, "code": format!("code-{subject}")});
        self.send("POST", &format!("/auth/{provider}/complete"), None, Some(finish)).await
    }

    /// The user id behind a member token.
    pub async fn findSessionUser(&self, token: &str) -> Option<Uuid> {
        let row: Option<(Uuid,)> = sqlx::query_as("SELECT user_id FROM sessions WHERE token_hash = $1")
            .bind(Sha256::digest(token.as_bytes()).to_vec()).fetch_optional(self.pool()).await.unwrap();
        row.map(|(userId,)| userId)
    }

    /// A sticker this user owns (as the worker would store it).
    pub async fn insertSticker(&self, stickerId: &str, ownerIds: &[Uuid]) {
        sqlx::query("INSERT INTO stickers(id, kind, name, engine, creator_id, metadata) VALUES($1, 'sticker', '키링', 'sam2-gaussian', $2, '{\"engine\": \"sam2-gaussian\"}')")
            .bind(stickerId).bind(ownerIds[0]).execute(self.pool()).await.unwrap();
        for ownerId in ownerIds {
            sqlx::query("INSERT INTO sticker_ownership(sticker_id, user_id) VALUES($1, $2)")
                .bind(stickerId).bind(ownerId).execute(self.pool()).await.unwrap();
        }
        let folder = self.dataPath().join("assets").join(stickerId);
        std::fs::create_dir_all(&folder).unwrap();
        std::fs::write(folder.join("sticker.png"), makePng(40, 40)).unwrap();
    }

    pub async fn stop(self) {
        drop(self.router);
        self.appState.getDatabasePool().close().await;
        let mut admin = PgConnection::connect(&self.adminUrl).await.unwrap();
        let dropDatabase = format!("DROP DATABASE IF EXISTS {} WITH (FORCE)", self.databaseName);
        admin.execute(sqlx::AssertSqlSafe(dropDatabase)).await.unwrap();
    }
}

pub fn repositoryRoot() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn writeSettings(dataDirectory: &Path) {
    let mut settings = serde_json::Map::new();
    for (prefix, provider) in [("GOOGLE_", "google"), ("KAKAO_", "kakao"), ("NAVER_LOGIN_", "naver")] {
        settings.insert(format!("{prefix}CLIENT_ID"), json!(format!("{provider}-client")));
        settings.insert(format!("{prefix}CLIENT_SECRET"), json!(format!("{provider}-secret")));
    }
    std::fs::write(dataDirectory.join("auth.local.json"), Value::Object(settings).to_string()).unwrap();
    std::fs::write(dataDirectory.join("search-service.key"), format!("{SEARCH_KEY}\n")).unwrap();
}

pub fn makePng(width: u32, height: u32) -> Vec<u8> {
    let picture = image::DynamicImage::ImageRgb8(image::RgbImage::from_pixel(width, height, image::Rgb([240, 120, 40])));
    let mut bytes = Cursor::new(Vec::new());
    picture.write_to(&mut bytes, image::ImageFormat::Png).unwrap();
    bytes.into_inner()
}

fn buildMultipart(parts: &[(&str, Option<&str>, &[u8])]) -> Vec<u8> {
    let mut body = Vec::new();
    for (name, fileName, content) in parts {
        body.extend(format!("--{BOUNDARY}\r\n").as_bytes());
        match fileName {
            Some(fileName) => body.extend(format!("Content-Disposition: form-data; name=\"{name}\"; filename=\"{fileName}\"\r\nContent-Type: application/octet-stream\r\n\r\n").as_bytes()),
            None => body.extend(format!("Content-Disposition: form-data; name=\"{name}\"\r\n\r\n").as_bytes()),
        }
        body.extend(*content);
        body.extend(b"\r\n");
    }
    body.extend(format!("--{BOUNDARY}--\r\n").as_bytes());
    body
}

/// The stand-in provider (`/oauth/<provider>/{token,profile,revoke}`) and
/// search service (`/search-service/{barcode,search}`). Returns the base.
async fn startFakeServices(fakeRecord: FakeRecord) -> String {
    let (revoked, barcodes, searches) = (fakeRecord.revokedTokens.clone(), fakeRecord.barcodeCalls.clone(), fakeRecord.searchCalls.clone());
    let fakeRouter = Router::new()
        .route("/oauth/{provider}/token", post(fakeToken))
        .route("/oauth/{provider}/profile", get(fakeProfile))
        .route("/oauth/{provider}/revoke", post(move |body: String| async move {
            revoked.lock().unwrap().push(body);
            StatusCode::OK
        }))
        .route("/search-service/barcode", get(move |headers: HeaderMap, Query(query): Query<std::collections::HashMap<String, String>>| async move {
            fakeBarcode(&barcodes, &headers, query.get("code").cloned().unwrap_or_default())
        }))
        .route("/search-service/search", post(move |headers: HeaderMap, body: axum::Json<Value>| async move {
            fakeSearch(&searches, &headers, body.0).await
        }));
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = listener.local_addr().unwrap();
    tokio::spawn(async move { axum::serve(listener, fakeRouter).await.unwrap() });
    format!("http://{address}")
}

/// `code=code-<subject>` → `access_token=at-<subject>`; anything else 400.
async fn fakeToken(UrlPath(_provider): UrlPath<String>, body: String) -> axum::response::Response {
    let form: std::collections::HashMap<String, String> = url::form_urlencoded::parse(body.as_bytes()).into_owned().collect();
    let subject = form.get("code").and_then(|code| code.strip_prefix("code-")).map(str::to_owned);
    let secretOk = form.get("client_secret").is_some_and(|secret| secret.ends_with("-secret"));
    match subject.filter(|_| secretOk && form.get("grant_type").map(String::as_str) == Some("authorization_code")) {
        Some(subject) => axum::Json(json!({"access_token": format!("at-{subject}"), "token_type": "bearer"})).into_response(),
        None => (StatusCode::BAD_REQUEST, axum::Json(json!({"error": "invalid_grant"}))).into_response(),
    }
}

async fn fakeProfile(UrlPath(provider): UrlPath<String>, headers: HeaderMap) -> axum::response::Response {
    let bearer = headers.get("authorization").and_then(|value| value.to_str().ok()).unwrap_or_default();
    let subject = match bearer.strip_prefix("Bearer at-") {
        Some(subject) => subject.to_owned(),
        None => return StatusCode::UNAUTHORIZED.into_response(),
    };
    let profile = match provider.as_str() {
        "google" => json!({"sub": subject, "email": "someone@example.com", "name": "Someone"}),
        "kakao" => json!({"id": subject.parse::<i64>().map(Value::from).unwrap_or(Value::from(subject.clone())), "properties": {"nickname": "카카오"}}),
        _ => json!({"resultcode": "00", "message": "success", "response": {"id": subject, "email": "n@example.com"}}),
    };
    axum::Json(profile).into_response()
}

fn fakeBarcode(barcodes: &Mutex<Vec<String>>, headers: &HeaderMap, code: String) -> axum::response::Response {
    if headers.get("authorization").and_then(|value| value.to_str().ok()) != Some(&format!("Bearer {SEARCH_KEY}")) {
        return StatusCode::UNAUTHORIZED.into_response();
    }
    barcodes.lock().unwrap().push(code.clone());
    let answer = match code.as_str() {
        "036000291452" => json!({"state": "found", "cached": false, "item": {
            "barcode": "00036000291452", "title": "  Test Tissue  ", "url": "https://www.upcitemdb.com/upc/036000291452",
            "source": "UPCitemdb", "product_image_url": "https://img.shop.com/tissue.jpg"}}),
        "96385074" => json!({"state": "not_found", "cached": false}),
        _ => json!({"state": "rate_limited"}),
    };
    axum::Json(answer).into_response()
}

async fn fakeSearch(searches: &Mutex<Vec<Value>>, headers: &HeaderMap, body: Value) -> axum::response::Response {
    if headers.get("authorization").and_then(|value| value.to_str().ok()) != Some(&format!("Bearer {SEARCH_KEY}")) {
        return StatusCode::UNAUTHORIZED.into_response();
    }
    let query = body["query"].as_str().unwrap_or_default().to_owned();
    searches.lock().unwrap().push(body);
    tokio::time::sleep(Duration::from_millis(400)).await;
    if query == "fail" {
        return (StatusCode::SERVICE_UNAVAILABLE, axum::Json(json!({"detail": "검색 서버를 점검하고 있어요."}))).into_response();
    }
    axum::Json(json!({
        "items": [{"id": "cand-1", "title": "후보 굿즈", "url": "https://smartstore.naver.com/x/products/1",
                   "source": "네이버", "image_data": "data:image/jpeg;base64,AAAA", "similarity": 0.91}],
        "sources": [{"source": "네이버", "state": "ok"}],
    })).into_response()
}

/// Waits until the search is no longer running.
pub async fn waitForSearch(server: &TestServer, token: &str, searchId: &str) -> Value {
    for _ in 0..100 {
        let reply = server.send("GET", &format!("/api/goods/searches/{searchId}"), Some(token), None).await;
        if reply.json()["state"] != "running" {
            return reply.json();
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    panic!("search {searchId} never finished");
}

#[macro_export]
macro_rules! startServer {
    () => {
        match support::TestServer::start().await {
            Some(server) => server,
            None => return,
        }
    };
}
