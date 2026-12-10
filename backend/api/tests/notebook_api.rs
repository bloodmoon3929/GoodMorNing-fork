//! HTTP-level tests against a real PostgreSQL. Each test makes its own
//! database from TEST_DATABASE_URL (an admin connection) and drops it.
//! Without TEST_DATABASE_URL the tests are skipped.

#![allow(non_snake_case)]

use axum::Router;
use axum::body::Body;
use axum::http::{Request, StatusCode};
use http_body_util::BodyExt;
use serde_json::{Value, json};
use sqlx::{Connection, Executor, PgConnection};
use tower::ServiceExt;

use goodmorning_api::buildRouter;
use goodmorning_api::config::AppConfig;
use goodmorning_api::database::{applyMigrations, connectDatabase};
use goodmorning_api::state::AppState;

const APP_ORIGIN: &str = "https://niraaah.github.io";

struct TestServer {
    router: Router,
    adminUrl: String,
    databaseName: String,
}

impl TestServer {
    async fn start() -> Option<Self> {
        let adminUrl = std::env::var("TEST_DATABASE_URL").ok()?;
        let databaseName = format!("goodmorning_api_test_{}", uuid::Uuid::new_v4().simple());
        let mut admin = PgConnection::connect(&adminUrl).await.unwrap();
        // The name is generated here (hex only), so it is safe to splice in.
        admin.execute(sqlx::AssertSqlSafe(format!("CREATE DATABASE {databaseName}"))).await.unwrap();
        let databaseUrl = replaceDatabaseName(&adminUrl, &databaseName);
        let databasePool = connectDatabase(&databaseUrl).await.unwrap();
        let migrations = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../db/migrations");
        applyMigrations(&databasePool, &migrations).await.unwrap();
        let appConfig = AppConfig::new(databaseUrl, std::env::temp_dir(), "integration-test-key".into());
        let router = buildRouter(AppState::new(databasePool, appConfig));
        Some(Self { router, adminUrl, databaseName })
    }

    async fn send(&self, method: &str, path: &str, token: Option<&str>, body: Option<Value>) -> (StatusCode, Value) {
        let mut request = Request::builder().method(method).uri(path).header("origin", APP_ORIGIN);
        if let Some(token) = token {
            request = request.header("authorization", format!("Bearer {token}"));
        }
        let requestBody = body.map(|value| Body::from(value.to_string())).unwrap_or_default();
        let request = request.header("content-type", "application/json").body(requestBody).unwrap();
        let response = self.router.clone().oneshot(request).await.unwrap();
        let status = response.status();
        let bytes = response.into_body().collect().await.unwrap().to_bytes();
        (status, serde_json::from_slice(&bytes).unwrap_or(Value::Null))
    }

    async fn createVisitor(&self) -> String {
        let (status, body) = self.send("POST", "/auth/guest", None, None).await;
        assert_eq!(status, StatusCode::OK);
        body["token"].as_str().unwrap().to_owned()
    }

    async fn stop(self) {
        drop(self.router);
        let mut admin = PgConnection::connect(&self.adminUrl).await.unwrap();
        let dropDatabase = format!("DROP DATABASE IF EXISTS {} WITH (FORCE)", self.databaseName);
        admin.execute(sqlx::AssertSqlSafe(dropDatabase)).await.unwrap();
    }
}

fn replaceDatabaseName(adminUrl: &str, databaseName: &str) -> String {
    let (base, _) = adminUrl.rsplit_once('/').unwrap();
    format!("{base}/{databaseName}")
}

#[tokio::test]
async fn visitorFlowAndCallerDescription() {
    let server = match TestServer::start().await {
        Some(server) => server,
        None => return,
    };
    let (status, body) = server.send("GET", "/auth/me", None, None).await;
    assert_eq!((status, body["detail"].as_str()), (StatusCode::UNAUTHORIZED, Some("접속 링크로 먼저 로그인해 주세요.")));
    let token = server.createVisitor().await;
    assert!(token.starts_with("guest."));
    let (status, body) = server.send("GET", "/auth/me", Some(&token), None).await;
    assert_eq!((status, body), (StatusCode::OK, json!({"kind": "guest"})));
    let (status, _) = server.send("GET", "/auth/me", Some("guest.1.2.3"), None).await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
    server.stop().await;
}

#[tokio::test]
async fn booksPagesAndCovers() {
    let server = match TestServer::start().await {
        Some(server) => server,
        None => return,
    };
    let token = server.createVisitor().await;
    let (_, books) = server.send("GET", "/api/notebook/books", Some(&token), None).await;
    assert_eq!(books, json!([{"id": "", "title": "나의 수집 다이어리", "design": "forest"}]));
    let (status, created) = server.send("POST", "/api/notebook/books", Some(&token), Some(json!({"title": " 여름 굿즈 "}))).await;
    assert_eq!((status, created["title"].as_str()), (StatusCode::CREATED, Some("여름 굿즈")));
    let book = created["id"].as_str().unwrap().to_owned();
    assert_eq!(book.len(), 32);
    let (_, keys) = server.send("GET", &format!("/api/notebook/pages?book={book}"), Some(&token), None).await;
    assert_eq!(keys, json!([]));
    let (status, appended) = server.send("POST", &format!("/api/notebook/pages?book={book}"), Some(&token), None).await;
    assert_eq!((status, appended["key"].as_str().map(str::to_owned)), (StatusCode::CREATED, Some(format!("book:{book}:page:2"))));
    let page = json!({"items": [], "diaryLayout": [{"source": "photozone", "x": 10}], "paperStyle": {"color": "sky"}});
    let (status, _) = server.send("PUT", &format!("/api/notebook/pages/book:{book}:page:1"), Some(&token), Some(page.clone())).await;
    assert_eq!(status, StatusCode::OK);
    let (_, stored) = server.send("GET", &format!("/api/notebook/pages/book:{book}:page:1"), Some(&token), None).await;
    assert_eq!(stored, page);
    let cover = json!({"title": "새 이름", "items": [], "diaryLayout": [], "photo": null});
    server.send("PUT", &format!("/api/notebook/pages/book:{book}:cover"), Some(&token), Some(cover)).await;
    let (_, books) = server.send("GET", "/api/notebook/books", Some(&token), None).await;
    assert_eq!((books[1]["title"].as_str(), books[1]["design"].as_str()), (Some("새 이름"), Some("forest")));
    checkCoverDesign(&server, &token, &book).await;
    let (_, firstPage) = server.send("GET", "/api/notebook/pages/story:chiikawa", Some(&token), None).await;
    assert_eq!(firstPage, Value::Null);
    server.stop().await;
}

#[tokio::test]
async fn diariesArePrivateAndInputIsChecked() {
    let server = match TestServer::start().await {
        Some(server) => server,
        None => return,
    };
    let owner = server.createVisitor().await;
    let stranger = server.createVisitor().await;
    let (_, created) = server.send("POST", "/api/notebook/books", Some(&owner), Some(json!({"title": "비밀"}))).await;
    let book = created["id"].as_str().unwrap().to_owned();
    let (status, body) = server.send("GET", &format!("/api/notebook/pages/book:{book}:page:1"), Some(&stranger), None).await;
    assert_eq!((status, body["detail"].as_str()), (StatusCode::NOT_FOUND, Some("다이어리를 찾지 못했어요.")));
    let (status, _) = server.send("GET", "/api/notebook/pages/page:0", Some(&owner), None).await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
    let foreignSticker = json!({"items": [{"preview": {"__gmAsset": "not-mine", "part": "thumbnail"}}], "diaryLayout": []});
    let (status, body) = server.send("PUT", "/api/notebook/pages/page:2", Some(&owner), Some(foreignSticker)).await;
    assert_eq!((status, body["detail"].as_str()), (StatusCode::NOT_FOUND, Some("스티커를 찾지 못했어요.")));
    let (status, _) = server.send("POST", "/api/notebook/books", Some(&owner), Some(json!({"title": "   "}))).await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
    server.stop().await;
}

#[tokio::test]
async fn safeStoresStyleStickersAndPolaroids() {
    let server = match TestServer::start().await {
        Some(server) => server,
        None => return,
    };
    let token = server.createVisitor().await;
    let (_, empty) = server.send("GET", "/api/notebook/pages/home-note", Some(&token), None).await;
    assert_eq!(empty, Value::Null);
    let safe = json!({"items": [{"id": "s1", "finish": "magnet"}], "diaryLayout": [{"id": "p1", "source": "photozone"}],
                      "photo": null, "cabinetStyle": {"name": "내 금고", "color": "sky", "size": "compact"}});
    let (status, _) = server.send("PUT", "/api/notebook/pages/home-note", Some(&token), Some(safe)).await;
    assert_eq!(status, StatusCode::OK);
    let (_, stored) = server.send("GET", "/api/notebook/pages/home-note", Some(&token), None).await;
    assert_eq!(stored["items"][0]["finish"], "sticker");
    assert_eq!(stored["diaryLayout"][0]["id"], "p1");
    assert_eq!(stored["cabinetStyle"], json!({"name": "내 금고", "color": "sky", "size": "compact"}));
    let (status, _) = server.send("PUT", "/api/notebook/pages/home-note", Some(&token), Some(json!({"items": [], "diaryLayout": [], "cabinetStyle": {"color": "gold"}}))).await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
    server.stop().await;
}

#[tokio::test]
async fn studyUploadsRequireConsentAndKeepAnIdenticalRetry() {
    let server = match TestServer::start().await { Some(server) => server, None => return };
    let token = server.createVisitor().await;
    let path = "/api/study/sessions";
    let mut record = json!({
        "schema_version": 1, "session_id": "1796367600000-123456789",
        "started_at": "2026-12-04T07:00:00Z", "ended_at": "2026-12-04T07:01:00Z",
        "storage_incomplete": false, "server_consent": true,
        "events": [
            {"seq": 1, "ts": "2026-12-04T07:00:00Z", "t_session_ms": 0, "screen": "safe", "event": "session_start"},
            {"seq": 2, "ts": "2026-12-04T07:00:02Z", "t_session_ms": 2000, "screen": "safe", "event": "pointer",
             "data": {"kind": "touch", "gesture": "tap", "x_pct": 12, "y_pct": 28, "viewport_width": 390, "viewport_height": 844}},
            {"seq": 3, "ts": "2026-12-04T07:00:03Z", "t_session_ms": 3000, "screen": "diary", "page": 2, "event": "page_view",
             "data": {"page": 2, "pages": 3, "editing": false}},
            {"seq": 4, "ts": "2026-12-04T07:00:04Z", "t_session_ms": 4000, "screen": "diary", "page": 2, "event": "pointer",
             "data": {"kind": "mouse", "gesture": "tap", "x_pct": 50, "y_pct": 50, "element": {"role": "button", "label": "새 장"}}},
            {"seq": 5, "ts": "2026-12-04T07:00:05Z", "t_session_ms": 5000, "screen": "diary", "page": 2, "event": "api",
             "data": {"method": "PUT", "route": "/api/notebook/pages/:id", "status": 200, "duration_ms": 120, "result": "success"}},
            {"seq": 6, "ts": "2026-12-04T07:00:06Z", "t_session_ms": 6000, "screen": "treasure_box", "event": "result", "target": "sticker_job",
             "data": {"result": "failure", "reason": "job_failed"}},
            {"seq": 7, "ts": "2026-12-04T07:00:07Z", "t_session_ms": 7000, "screen": "safe", "event": "error", "data": {"error_type": "widgets_library_flutter_error"}},
            {"seq": 8, "ts": "2026-12-04T07:01:00Z", "t_session_ms": 60000, "screen": "safe", "event": "session_end"}
        ]
    });
    assert_eq!(server.send("PUT", path, None, Some(record.clone())).await.0, StatusCode::UNAUTHORIZED);
    let mut unconsented = record.clone();
    unconsented["server_consent"] = json!(false);
    assert_eq!(server.send("PUT", path, Some(&token), Some(unconsented)).await.0, StatusCode::UNPROCESSABLE_ENTITY);
    let mut extra = record.clone();
    extra["events"][1]["data"]["text"] = json!("example note");
    assert_eq!(server.send("PUT", path, Some(&token), Some(extra)).await.0, StatusCode::UNPROCESSABLE_ENTITY);
    for (pointer, field, value) in [(3, "element", json!({"role": "button", "label": "a
b"})), (3, "element", json!({"role": "window"})),
                                    (4, "route", json!("/api/notebook/pages/BOOK1")), (4, "method", json!("PATCH")), (5, "result", json!("maybe"))] {
        let mut invalid = record.clone();
        invalid["events"][pointer]["data"][field] = value;
        assert_eq!(server.send("PUT", path, Some(&token), Some(invalid)).await.0, StatusCode::UNPROCESSABLE_ENTITY, "{field}");
    }
    for _ in 0..2 {
        assert_eq!(server.send("PUT", path, Some(&token), Some(record.clone())).await, (StatusCode::OK, json!({"saved":true})));
    }
    record["events"][1]["data"]["x_pct"] = json!(20);
    assert_eq!(server.send("PUT", path, Some(&token), Some(record.clone())).await.0, StatusCode::CONFLICT);
    let mut second = record.clone();
    second["session_id"] = json!("1796367600001-42");
    second["events"][1]["data"]["x_pct"] = json!(12);
    assert_eq!(server.send("PUT", path, Some(&token), Some(second)).await.0, StatusCode::OK);
    // Stored records cannot be listed, even with a valid visitor token.
    for query in [path.to_owned(), format!("{path}?limit=1"), format!("{path}?after=bad")] {
        for credential in [None, Some(token.as_str())] {
            let (status, body) = server.send("GET", &query, credential, None).await;
            assert_eq!(status, StatusCode::METHOD_NOT_ALLOWED);
            assert!(body.get("sessions").is_none());
        }
    }
    let database = replaceDatabaseName(&server.adminUrl, &server.databaseName);
    let mut connection = PgConnection::connect(&database).await.unwrap();
    let stored: Vec<Value> = sqlx::query_scalar("SELECT payload FROM study_sessions").fetch_all(&mut connection).await.unwrap();
    assert_eq!(stored.len(), 2);
    assert!(stored.iter().all(|payload| payload["events"][1]["data"]["x_pct"] == 12));
    drop(connection);
    server.stop().await;
}

/// A cover keeps its design through a title-only rename; unknown designs are refused.
async fn checkCoverDesign(server: &TestServer, token: &str, book: &str) {
    let coverPath = format!("/api/notebook/pages/book:{book}:cover");
    let berry = json!({"title": "새 이름", "design": "berry", "items": [], "diaryLayout": []});
    assert_eq!(server.send("PUT", &coverPath, Some(token), Some(berry)).await.0, StatusCode::OK);
    let renamed = json!({"title": "다른 이름", "items": [], "diaryLayout": []});
    assert_eq!(server.send("PUT", &coverPath, Some(token), Some(renamed)).await.0, StatusCode::OK);
    let (_, cover) = server.send("GET", &coverPath, Some(token), None).await;
    assert_eq!((cover["title"].as_str(), cover["design"].as_str()), (Some("다른 이름"), Some("berry")));
    let (_, books) = server.send("GET", "/api/notebook/books", Some(token), None).await;
    assert_eq!(books[1]["design"], "berry");
    let unknown = json!({"title": "다른 이름", "design": "neon", "items": [], "diaryLayout": []});
    let (status, body) = server.send("PUT", &coverPath, Some(token), Some(unknown)).await;
    assert_eq!((status, body["detail"].as_str()), (StatusCode::UNPROCESSABLE_ENTITY, Some("다이어리 표지 디자인을 확인해 주세요.")));
}
