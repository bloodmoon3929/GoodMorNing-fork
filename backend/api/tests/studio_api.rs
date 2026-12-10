//! Stage 2 HTTP tests against a real PostgreSQL: treasure box, bin, files,
//! notebook attachments, photos, the sticker job queue and the AI worker
//! proxy. Each test makes its own database from TEST_DATABASE_URL and its
//! own data directory. Without TEST_DATABASE_URL the tests are skipped.

#![allow(non_snake_case)]

use std::io::Cursor;
use std::path::{Path, PathBuf};

use axum::Router;
use axum::body::{Body, Bytes};
use axum::http::{HeaderMap, Request, StatusCode};
use chrono::Utc;
use http_body_util::BodyExt;
use serde_json::{Value, json};
use sqlx::{Connection, Executor, PgConnection, PgPool};
use tower::ServiceExt;

use goodmorning_api::buildRouter;
use goodmorning_api::config::AppConfig;
use goodmorning_api::database::{applyMigrations, connectDatabase};
use goodmorning_api::service::studio_maintenance::{purgeExpiredTrash, recoverInterruptedJobs, seedSampleStickers};
use goodmorning_api::state::AppState;

const APP_ORIGIN: &str = "https://niraaah.github.io";
const BOUNDARY: &str = "goodmorning-test-boundary";

struct TestServer {
    router: Router,
    appState: AppState,
    adminUrl: String,
    databaseName: String,
    dataDirectory: tempfile::TempDir,
}

struct Reply {
    status: StatusCode,
    headers: HeaderMap,
    bytes: Bytes,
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
        Self::startWithWorker("http://127.0.0.1:9").await
    }

    async fn startWithWorker(workerUrl: &str) -> Option<Self> {
        let adminUrl = std::env::var("TEST_DATABASE_URL").ok()?;
        let databaseName = format!("goodmorning_api_test_{}", uuid::Uuid::new_v4().simple());
        let mut admin = PgConnection::connect(&adminUrl).await.unwrap();
        admin.execute(sqlx::AssertSqlSafe(format!("CREATE DATABASE {databaseName}"))).await.unwrap();
        let databaseUrl = replaceDatabaseName(&adminUrl, &databaseName);
        let databasePool = connectDatabase(&databaseUrl).await.unwrap();
        applyMigrations(&databasePool, &repositoryRoot().join("backend/db/migrations")).await.unwrap();
        let dataDirectory = tempfile::tempdir().unwrap();
        let mut appConfig = AppConfig::new(databaseUrl, dataDirectory.path().to_path_buf(), "integration-test-key".into());
        appConfig.pointSampleImagesAt(repositoryRoot().join("frontend/assets/samples"));
        appConfig.pointMlWorkerAt(workerUrl.to_owned());
        let appState = AppState::new(databasePool, appConfig);
        seedSampleStickers(&appState).await.unwrap();
        let router = buildRouter(appState.clone());
        Some(Self { router, appState, adminUrl, databaseName, dataDirectory })
    }

    fn pool(&self) -> &PgPool {
        self.appState.getDatabasePool()
    }

    fn dataPath(&self) -> &Path {
        self.dataDirectory.path()
    }

    async fn sendRaw(&self, method: &str, path: &str, token: Option<&str>, contentType: &str, body: Vec<u8>) -> Reply {
        let mut request = Request::builder().method(method).uri(path).header("origin", APP_ORIGIN);
        if let Some(token) = token {
            request = request.header("authorization", format!("Bearer {token}"));
        }
        let request = request.header("content-type", contentType).body(Body::from(body)).unwrap();
        let response = self.router.clone().oneshot(request).await.unwrap();
        let (parts, body) = response.into_parts();
        Reply { status: parts.status, headers: parts.headers, bytes: body.collect().await.unwrap().to_bytes() }
    }

    async fn send(&self, method: &str, path: &str, token: Option<&str>, body: Option<Value>) -> Reply {
        let requestBody = body.map(|value| value.to_string().into_bytes()).unwrap_or_default();
        self.sendRaw(method, path, token, "application/json", requestBody).await
    }

    async fn upload(&self, path: &str, token: &str, parts: &[(&str, Option<&str>, &[u8])]) -> Reply {
        let contentType = format!("multipart/form-data; boundary={BOUNDARY}");
        self.sendRaw("POST", path, Some(token), &contentType, buildMultipart(parts)).await
    }

    async fn createVisitor(&self) -> String {
        let reply = self.send("POST", "/auth/guest", None, None).await;
        assert_eq!(reply.status, StatusCode::OK);
        reply.json()["token"].as_str().unwrap().to_owned()
    }

    async fn addPhoto(&self, token: &str, name: &str, photo: &[u8]) -> Value {
        let reply = self.upload("/api/photos", token, &[("photo", Some("photo.png"), photo), ("name", None, name.as_bytes())]).await;
        assert_eq!(reply.status, StatusCode::CREATED, "{}", reply.detail());
        reply.json()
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

fn replaceDatabaseName(adminUrl: &str, databaseName: &str) -> String {
    let (base, _) = adminUrl.rsplit_once('/').unwrap();
    format!("{base}/{databaseName}")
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

fn encodeImage(width: u32, height: u32, format: image::ImageFormat) -> Vec<u8> {
    let picture = image::DynamicImage::ImageRgb8(image::RgbImage::from_pixel(width, height, image::Rgb([240, 120, 40])));
    let mut bytes = Cursor::new(Vec::new());
    picture.write_to(&mut bytes, format).unwrap();
    bytes.into_inner()
}

fn makePng() -> Vec<u8> {
    encodeImage(96, 64, image::ImageFormat::Png)
}

fn makeGlb(declaredLength: u32, version: u32) -> Vec<u8> {
    let mut glb = b"glTF".to_vec();
    glb.extend(version.to_le_bytes());
    glb.extend(declaredLength.to_le_bytes());
    glb.extend([0u8; 12]);
    glb
}

macro_rules! startServer {
    ($starter:expr) => {
        match $starter.await {
            Some(server) => server,
            None => return,
        }
    };
}

#[tokio::test]
async fn assetsIncludeSamplesAndTrashNeedsTheExactName() {
    let server = startServer!(TestServer::start());
    let token = server.createVisitor().await;
    let assets = server.send("GET", "/api/assets", Some(&token), None).await.json();
    let sampleIds: Vec<&str> = assets.as_array().unwrap().iter().map(|asset| asset["id"].as_str().unwrap()).collect();
    assert_eq!(sampleIds.len(), 3);
    assert!(sampleIds.contains(&"pochita"));
    assert_eq!(assets[0]["engine"], "sam3d-sample");
    assert_eq!(assets[0]["metadata"], json!({"sample": true}));
    assert!(server.dataPath().join("assets/pochita/sticker.png").is_file());

    let photo = server.addPhoto(&token, "여름 바다", &makePng()).await;
    let photoId = photo["id"].as_str().unwrap().to_owned();
    assert_eq!((photo["kind"].as_str(), photo["engine"].as_str(), photo["model"].clone()), (Some("photo"), Some("photo"), Value::Null));
    assert_eq!(photo["thumbnail"], format!("/files/{photoId}/sticker.png"));
    let assets = server.send("GET", "/api/assets", Some(&token), None).await.json();
    assert_eq!((assets.as_array().unwrap().len(), assets[0]["id"].as_str()), (4, Some(photoId.as_str())));

    let trashPath = format!("/api/assets/{photoId}/trash");
    let reply = server.send("POST", &trashPath, Some(&token), Some(json!({"name": "여름"}))).await;
    assert_eq!((reply.status, reply.detail().as_str()), (StatusCode::UNPROCESSABLE_ENTITY, "스티커 이름을 정확히 입력해야 삭제할 수 있어요."));
    let reply = server.send("POST", &trashPath, Some(&token), None).await;
    assert_eq!(reply.status, StatusCode::UNPROCESSABLE_ENTITY);
    let reply = server.send("POST", "/api/assets/pochita/trash", Some(&token), Some(json!({"name": "김입덕"}))).await;
    assert_eq!(reply.status, StatusCode::FORBIDDEN);
    let reply = server.send("POST", "/api/assets/unknown-id/trash", Some(&token), Some(json!({"name": "x"}))).await;
    assert_eq!((reply.status, reply.detail().as_str()), (StatusCode::NOT_FOUND, "에셋을 찾지 못했어요."));
    let reply = server.send("POST", &trashPath, Some(&token), Some(json!({"name": "여름 바다"}))).await;
    assert_eq!((reply.status, reply.json()), (StatusCode::OK, json!({"trashed": true, "id": photoId})));

    let assets = server.send("GET", "/api/assets", Some(&token), None).await.json();
    assert_eq!(assets.as_array().unwrap().len(), 3);
    let assets = server.send("GET", "/api/assets?include_deleted=true", Some(&token), None).await.json();
    assert_eq!(assets.as_array().unwrap().len(), 4);
    let trash = server.send("GET", "/api/trash", Some(&token), None).await.json();
    assert_eq!((trash.as_array().unwrap().len(), trash[0]["id"].as_str()), (1, Some(photoId.as_str())));
    assert!(trash[0]["deleted_at"].as_str().unwrap().ends_with("+00:00"));

    let stranger = server.createVisitor().await;
    let reply = server.send("POST", &format!("/api/trash/{photoId}/restore"), Some(&stranger), None).await;
    assert_eq!(reply.status, StatusCode::NOT_FOUND);
    let reply = server.send("POST", &format!("/api/trash/{photoId}/restore"), Some(&token), None).await;
    assert_eq!(reply.json(), json!({"restored": true, "id": photoId}));
    assert_eq!(server.send("GET", "/api/trash", Some(&token), None).await.json(), json!([]));
    assert_eq!(server.send("GET", "/api/assets", Some(&stranger), None).await.json().as_array().unwrap().len(), 3);
    server.stop().await;
}

#[tokio::test]
async fn restartingReplacesEarlierSampleStickers() {
    let server = startServer!(TestServer::start());
    sqlx::query("UPDATE stickers SET name = '포치타' WHERE id = 'pochita'").execute(server.pool()).await.unwrap();
    let sampleFolder = server.dataPath().join("assets/pochita");
    std::fs::write(sampleFolder.join("sticker.png"), b"earlier sample").unwrap();
    std::fs::write(sampleFolder.join("sticker.glb"), b"earlier model").unwrap();
    seedSampleStickers(&server.appState).await.unwrap();
    let name: String = sqlx::query_scalar("SELECT name FROM stickers WHERE id = 'pochita'").fetch_one(server.pool()).await.unwrap();
    let expected = std::fs::read(repositoryRoot().join("frontend/assets/samples/ipduk.png")).unwrap();
    assert_eq!((name.as_str(), std::fs::read(sampleFolder.join("sticker.png")).unwrap()), ("김입덕", expected));
    assert!(!sampleFolder.join("sticker.glb").exists());
}

#[tokio::test]
async fn filesAreServedOnlyToOwnersAndForSamples() {
    let server = startServer!(TestServer::start());
    let owner = server.createVisitor().await;
    let stranger = server.createVisitor().await;
    let photoId = server.addPhoto(&owner, "사진", &makePng()).await["id"].as_str().unwrap().to_owned();
    let filePath = format!("/files/{photoId}/sticker.png");

    let reply = server.send("GET", &filePath, Some(&owner), None).await;
    assert_eq!((reply.status, reply.header("content-type").as_str()), (StatusCode::OK, "image/png"));
    assert_eq!(reply.header("cache-control"), "private, no-store");
    assert_eq!(image::load_from_memory(&reply.bytes).unwrap().width(), 96);
    let reply = server.send("GET", &filePath, Some(&stranger), None).await;
    assert_eq!((reply.status, reply.detail().as_str()), (StatusCode::NOT_FOUND, "파일을 찾지 못했어요."));
    assert_eq!(server.send("GET", &filePath, None, None).await.status, StatusCode::UNAUTHORIZED);
    assert_eq!(server.send("GET", "/files/pochita/sticker.png", Some(&stranger), None).await.status, StatusCode::OK);
    assert_eq!(server.send("GET", "/files/pochita/sticker.glb", Some(&stranger), None).await.status, StatusCode::NOT_FOUND);
    for badPath in [format!("/files/{photoId}/source.png"), format!("/files/{photoId}/photo.gif"), "/files/..%2Fdata/sticker.png".to_owned()] {
        assert_eq!(server.send("GET", &badPath, Some(&owner), None).await.status, StatusCode::NOT_FOUND, "{badPath}");
    }

    let gif = encodeImage(48, 40, image::ImageFormat::Gif);
    let gifId = server.addPhoto(&owner, "움짤", &gif).await["id"].as_str().unwrap().to_owned();
    let reply = server.send("GET", &format!("/files/{gifId}/sticker.png"), Some(&owner), None).await;
    assert_eq!((reply.header("content-type").as_str(), reply.bytes.to_vec()), ("image/gif", gif));
    assert!(server.dataPath().join(format!("assets/{gifId}/sticker.png")).is_file());

    // A trashed asset stays readable by its owner (pages may still show it).
    server.send("POST", &format!("/api/assets/{photoId}/trash"), Some(&owner), Some(json!({"name": "사진"}))).await;
    assert_eq!(server.send("GET", &filePath, Some(&owner), None).await.status, StatusCode::OK);
    server.stop().await;
}

#[tokio::test]
async fn photoUploadsFollowTheImageRules() {
    let server = startServer!(TestServer::start());
    let token = server.createVisitor().await;
    let unnamed = server.upload("/api/photos", &token, &[("photo", Some("a.jpg"), &encodeImage(64, 64, image::ImageFormat::Jpeg))]).await;
    assert_eq!((unnamed.status, unnamed.json()["name"].as_str()), (StatusCode::CREATED, Some("나의 사진")));
    let reply = server.upload("/api/photos", &token, &[("photo", Some("a.png"), &encodeImage(20, 64, image::ImageFormat::Png))]).await;
    assert_eq!((reply.status, reply.detail().as_str()), (StatusCode::BAD_REQUEST, "사진의 가로·세로는 32px 이상이어야 합니다."));
    let reply = server.upload("/api/photos", &token, &[("photo", Some("a.txt"), b"hello")]).await;
    assert_eq!(reply.status, StatusCode::BAD_REQUEST);
    let reply = server.upload("/api/photos", &token, &[("name", None, "이름만".as_bytes())]).await;
    assert_eq!((reply.status, reply.detail().as_str()), (StatusCode::UNPROCESSABLE_ENTITY, "사진을 선택해 주세요."));
    let wideGif = encodeImage(1700, 40, image::ImageFormat::Gif);
    let reply = server.upload("/api/photos", &token, &[("photo", Some("a.gif"), &wideGif)]).await;
    assert_eq!((reply.status, reply.detail().as_str()), (StatusCode::BAD_REQUEST, "GIF는 가로·세로 1600px, 120프레임 이하로 올려 주세요."));
    let tooBig = vec![0u8; 16 * 1024 * 1024 + 1];
    let reply = server.upload("/api/photos", &token, &[("photo", Some("big.png"), &tooBig)]).await;
    assert_eq!((reply.status, reply.detail().as_str()), (StatusCode::PAYLOAD_TOO_LARGE, "사진은 16MB 이하로 올려 주세요."));
    let reply = server.sendRaw("POST", "/api/photos", Some(&token), "text/plain", b"x".to_vec()).await;
    assert_eq!((reply.status, reply.detail().as_str()), (StatusCode::UNPROCESSABLE_ENTITY, "보낸 내용을 확인해 주세요."));
    server.stop().await;
}

#[tokio::test]
async fn notebookAttachmentsAreOwnedAndValidated() {
    let server = startServer!(TestServer::start());
    let owner = server.createVisitor().await;
    let stranger = server.createVisitor().await;
    let reply = server.upload("/api/notebook/files", &owner, &[("attachment", Some("a.jpg"), &encodeImage(80, 50, image::ImageFormat::Jpeg))]).await;
    assert_eq!(reply.status, StatusCode::CREATED);
    let uploaded = reply.json();
    let fileId = uploaded["__gmFile"].as_str().unwrap().to_owned();
    assert_eq!((fileId.len(), uploaded["name"].as_str(), uploaded["type"].as_str()), (64, Some("photo.png"), Some("image/png")));
    let again = server.upload("/api/notebook/files", &owner, &[("attachment", Some("a.jpg"), &encodeImage(80, 50, image::ImageFormat::Jpeg))]).await;
    assert_eq!(again.json()["__gmFile"].as_str(), Some(fileId.as_str()));
    let otherOwner = server.upload("/api/notebook/files", &stranger, &[("attachment", Some("a.jpg"), &encodeImage(80, 50, image::ImageFormat::Jpeg))]).await;
    assert_ne!(otherOwner.json()["__gmFile"].as_str(), Some(fileId.as_str()));

    let download = server.send("GET", &format!("/api/notebook/files/{fileId}"), Some(&owner), None).await;
    assert_eq!((download.status, download.header("content-type").as_str()), (StatusCode::OK, "image/png"));
    assert_eq!(image::load_from_memory(&download.bytes).unwrap().height(), 50);
    assert_eq!(server.send("GET", &format!("/api/notebook/files/{fileId}"), Some(&stranger), None).await.status, StatusCode::NOT_FOUND);
    assert_eq!(server.send("GET", "/api/notebook/files/not-hex", Some(&owner), None).await.status, StatusCode::NOT_FOUND);
    let page = json!({"items": [], "diaryLayout": [{"photo": {"__gmFile": fileId}}]});
    assert_eq!(server.send("PUT", "/api/notebook/pages/page:2", Some(&owner), Some(page.clone())).await.status, StatusCode::OK);
    assert_eq!(server.send("PUT", "/api/notebook/pages/page:2", Some(&stranger), Some(page)).await.status, StatusCode::NOT_FOUND);

    let glb = makeGlb(24, 2);
    let reply = server.upload("/api/notebook/files", &owner, &[("attachment", Some("s.glb"), &glb)]).await;
    assert_eq!((reply.status, reply.json()["type"].as_str(), reply.json()["name"].as_str()), (StatusCode::CREATED, Some("model/gltf-binary"), Some("sticker.glb")));
    let glbId = reply.json()["__gmFile"].as_str().unwrap().to_owned();
    let download = server.send("GET", &format!("/api/notebook/files/{glbId}"), Some(&owner), None).await;
    assert_eq!((download.header("content-type").as_str(), download.bytes.to_vec()), ("model/gltf-binary", glb));
    let reply = server.upload("/api/notebook/files", &owner, &[("attachment", Some("s.glb"), &makeGlb(99, 2))]).await;
    assert_eq!((reply.status, reply.detail().as_str()), (StatusCode::UNPROCESSABLE_ENTITY, "올바른 GLB 파일이 아니에요."));
    let reply = server.upload("/api/notebook/files", &owner, &[("attachment", Some("x.bin"), b"plain text")]).await;
    assert_eq!(reply.status, StatusCode::UNPROCESSABLE_ENTITY);
    let tooBig = vec![7u8; 16 * 1024 * 1024 + 10];
    let reply = server.upload("/api/notebook/files", &owner, &[("attachment", Some("big"), &tooBig)]).await;
    assert_eq!((reply.status, reply.detail().as_str()), (StatusCode::PAYLOAD_TOO_LARGE, "사진 또는 GLB 파일은 16MB 이하로 올려 주세요."));
    server.stop().await;
}

#[tokio::test]
async fn stickerJobsAreQueuedListedAndRecovered() {
    let server = startServer!(TestServer::start());
    let token = server.createVisitor().await;
    let png = makePng();
    let parts: Vec<(&str, Option<&str>, &[u8])> = vec![
        ("photo", Some("goods.png"), &png), ("name", None, " 포치타 키링 ".as_bytes()),
        ("box", None, b"[0.1,0.1,0.9,0.9]"), ("goods_manual_title", None, "키링".as_bytes()),
    ];
    let reply = server.upload("/api/stickers", &token, &parts).await;
    assert_eq!(reply.status, StatusCode::ACCEPTED, "{}", reply.detail());
    let jobId = reply.json()["id"].as_str().unwrap().to_owned();
    assert_eq!(reply.json(), json!({"id": jobId, "state": "queued"}));
    assert!(server.dataPath().join(format!("assets/{jobId}/source.png")).is_file());
    let (input,): (Value,) = sqlx::query_as("SELECT input FROM ml_jobs").fetch_one(server.pool()).await.unwrap();
    assert_eq!((input["asset_id"].as_str(), input["background"].as_str()), (Some(jobId.as_str()), Some("auto")));
    // Since stage 4 the goods are resolved when queued: a title without a
    // link, barcode or search candidate links nothing.
    assert_eq!((input["box"].clone(), input["goods"].clone()), (json!([0.1, 0.1, 0.9, 0.9]), json!({})));

    let jobs = server.send("GET", "/api/jobs", Some(&token), None).await.json();
    assert_eq!(jobs.as_array().unwrap().len(), 1);
    let job = &jobs[0];
    assert_eq!((job["id"].as_str(), job["name"].as_str(), job["state"].as_str()), (Some(jobId.as_str()), Some("포치타 키링"), Some("queued")));
    assert_eq!((job["progress"].as_i64(), job["message"].as_str(), job["asset_id"].clone()), (Some(0), Some("차례를 기다리고 있어요"), Value::Null));
    let stranger = server.createVisitor().await;
    assert_eq!(server.send("GET", "/api/jobs", Some(&stranger), None).await.json(), json!([]));

    let reply = server.upload("/api/stickers", &token, &[("photo", Some("g.png"), &png), ("name", None, b"  ")]).await;
    assert_eq!((reply.status, reply.detail().as_str()), (StatusCode::UNPROCESSABLE_ENTITY, "스티커 이름을 입력해 주세요."));
    let reply = server.upload("/api/stickers", &token, &[("photo", Some("g.png"), &png), ("name", None, b"a"), ("box", None, b"[0,0,0.01,1]")]).await;
    assert_eq!((reply.status, reply.detail().as_str()), (StatusCode::UNPROCESSABLE_ENTITY, "굿즈를 감싸는 사각형을 선택해 주세요."));
    let jpeg = encodeImage(64, 64, image::ImageFormat::Jpeg);
    let reply = server.upload("/api/stickers", &token, &[("photo", Some("g.jpg"), &jpeg), ("name", None, b"a")]).await;
    assert_eq!((reply.status, reply.detail().as_str()), (StatusCode::BAD_REQUEST, "스티커는 정지 PNG 사진만 올릴 수 있어요."));
    let reply = server.upload("/api/stickers", &token, &[("photo", Some("g.png"), &png), ("name", None, b"a"), ("background", None, b"blur")]).await;
    assert_eq!(reply.status, StatusCode::UNPROCESSABLE_ENTITY);

    for _ in 0..3 {
        let reply = server.upload("/api/stickers", &token, &[("photo", Some("g.png"), &png), ("name", None, b"more")]).await;
        assert_eq!(reply.status, StatusCode::ACCEPTED);
    }
    let reply = server.upload("/api/stickers", &token, &[("photo", Some("g.png"), &png), ("name", None, b"too many")]).await;
    assert_eq!((reply.status, reply.detail().as_str()), (StatusCode::TOO_MANY_REQUESTS, "만드는 중인 스티커가 많아요. 잠시 후 다시 시도해 주세요."));

    let runningId = uuid::Uuid::parse_str(&jobId).unwrap();
    sqlx::query("UPDATE ml_jobs SET state = 'running', progress = 35 WHERE id = $1").bind(runningId).execute(server.pool()).await.unwrap();
    assert_eq!(recoverInterruptedJobs(server.pool()).await.unwrap(), 1);
    let jobs = server.send("GET", "/api/jobs", Some(&token), None).await.json();
    let recovered = jobs.as_array().unwrap().iter().find(|job| job["id"] == jobId).unwrap();
    assert_eq!((recovered["state"].as_str(), recovered["progress"].as_i64()), (Some("failed"), Some(0)));
    assert_eq!(recovered["message"], "서버가 재시작되어 중단됐어요. 다시 시도해 주세요.");
    assert_eq!(recoverInterruptedJobs(server.pool()).await.unwrap(), 0);
    server.stop().await;
}

#[tokio::test]
async fn trashIsPurgedAfterSevenDaysAtMidnight() {
    let server = startServer!(TestServer::start());
    let token = server.createVisitor().await;
    let oldId = server.addPhoto(&token, "오래된", &makePng()).await["id"].as_str().unwrap().to_owned();
    let recentId = server.addPhoto(&token, "최근", &makePng()).await["id"].as_str().unwrap().to_owned();
    for (assetId, name) in [(&oldId, "오래된"), (&recentId, "최근")] {
        server.send("POST", &format!("/api/assets/{assetId}/trash"), Some(&token), Some(json!({"name": name}))).await;
    }
    sqlx::query("UPDATE sticker_ownership SET trashed_at = now() - interval '9 days' WHERE sticker_id = $1")
        .bind(&oldId).execute(server.pool()).await.unwrap();
    let purged = purgeExpiredTrash(&server.appState, Utc::now()).await.unwrap();
    assert_eq!(purged, vec![oldId.clone()]);
    assert!(!server.dataPath().join(format!("assets/{oldId}")).exists());
    assert!(server.dataPath().join(format!("assets/{recentId}/sticker.png")).is_file());
    let trash = server.send("GET", "/api/trash", Some(&token), None).await.json();
    assert_eq!((trash.as_array().unwrap().len(), trash[0]["id"].as_str()), (1, Some(recentId.as_str())));
    let (sampleCount,): (i64,) = sqlx::query_as("SELECT count(*) FROM stickers WHERE engine = 'sample'").fetch_one(server.pool()).await.unwrap();
    assert_eq!(sampleCount, 3);
    assert!(purgeExpiredTrash(&server.appState, Utc::now()).await.unwrap().is_empty());
    server.stop().await;
}

/// A stand-in for `ml_worker.py`: healthy, and its preview answer depends on
/// the crop box so every proxy outcome can be checked.
async fn startFakeWorker() -> String {
    use axum::routing::{get, post};
    let preview = |headers: HeaderMap, body: Bytes| async move {
        let cropBox = headers.get("x-sticker-box").and_then(|value| value.to_str().ok()).unwrap_or_default().to_owned();
        assert!(image::load_from_memory(&body).is_ok());
        if cropBox.starts_with("[0.0,") {
            return (StatusCode::OK, body.to_vec());
        }
        if cropBox.starts_with("[0.5,") {
            return (StatusCode::UNPROCESSABLE_ENTITY, json!({"detail": "분리된 굿즈가 너무 작아요."}).to_string().into_bytes());
        }
        (StatusCode::TOO_MANY_REQUESTS, json!({"detail": "busy"}).to_string().into_bytes())
    };
    let health = || async { axum::Json(json!({"status": "worker", "gpu": {"device_id": 0}, "photo_ready": true, "depth_ready": true})) };
    let worker = Router::new().route("/health", get(health)).route("/preview", post(preview));
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = listener.local_addr().unwrap();
    tokio::spawn(async move { axum::serve(listener, worker).await.unwrap() });
    format!("http://{address}")
}

#[tokio::test]
async fn healthAndPreviewUseTheWorkerWhenItRuns() {
    let server = startServer!(TestServer::start());
    let health = server.send("GET", "/api/health", None, None).await;
    assert_eq!(health.status, StatusCode::OK);
    assert_eq!((health.json()["status"].as_str(), health.json()["worker_ready"].as_bool()), (Some("ok"), Some(false)));
    assert_eq!((health.json()["photo_ready"].as_bool(), health.json()["depth_ready"].as_bool()), (Some(false), Some(false)));
    let token = server.createVisitor().await;
    let reply = server.upload("/api/stickers/preview", &token, &[("photo", Some("p.png"), &makePng())]).await;
    assert_eq!(reply.status, StatusCode::SERVICE_UNAVAILABLE);
    server.stop().await;

    let server = startServer!(TestServer::startWithWorker(&startFakeWorker().await));
    let health = server.send("GET", "/api/health", None, None).await.json();
    assert_eq!((health["status"].as_str(), health["worker_ready"].as_bool(), health["photo_ready"].as_bool()), (Some("ok"), Some(true), Some(true)));
    assert_eq!(health["gpu"], json!({"device_id": 0}));
    let token = server.createVisitor().await;
    let png = makePng();
    let reply = server.upload("/api/stickers/preview", &token, &[("photo", Some("p.png"), &png)]).await;
    assert_eq!((reply.status, reply.header("cache-control").as_str()), (StatusCode::OK, "private, no-store"));
    use base64::Engine as _;
    let previewPng = base64::engine::general_purpose::STANDARD.decode(reply.json()["preview_png"].as_str().unwrap()).unwrap();
    assert_eq!(image::load_from_memory(&previewPng).unwrap().width(), 96);
    let reply = server.upload("/api/stickers/preview", &token, &[("photo", Some("p.png"), &png), ("box", None, b"[0.5,0,0.9,1]")]).await;
    assert_eq!((reply.status, reply.detail().as_str()), (StatusCode::UNPROCESSABLE_ENTITY, "분리된 굿즈가 너무 작아요."));
    let reply = server.upload("/api/stickers/preview", &token, &[("photo", Some("p.png"), &png), ("box", None, b"[0.2,0,0.9,1]")]).await;
    assert_eq!((reply.status, reply.detail().as_str()), (StatusCode::TOO_MANY_REQUESTS, "다른 사진을 분리하고 있어요. 잠시 후 다시 시도해 주세요."));
    let reply = server.upload("/api/stickers/preview", &token, &[("photo", Some("p.png"), &png), ("box", None, b"[0,0]")]).await;
    assert_eq!(reply.status, StatusCode::UNPROCESSABLE_ENTITY);
    server.stop().await;
}

#[tokio::test]
async fn permanentDeleteNeedsTheOwnerExactNameAndATrashedAsset() {
    let server = startServer!(TestServer::start());
    let owner = server.createVisitor().await;
    let stranger = server.createVisitor().await;
    let photo = server.addPhoto(&owner, "정리할 사진", &makePng()).await;
    let id = photo["id"].as_str().unwrap();
    let purge = format!("/api/trash/{id}/purge");
    let name = json!({"name": "정리할 사진"});
    assert_eq!(server.send("POST", &purge, Some(&owner), Some(name.clone())).await.status, StatusCode::NOT_FOUND);
    assert_eq!(server.send("POST", &format!("/api/assets/{id}/trash"), Some(&owner), Some(name.clone())).await.status, StatusCode::OK);
    assert_eq!(server.send("POST", &purge, Some(&stranger), Some(name.clone())).await.status, StatusCode::NOT_FOUND);
    assert_eq!(server.send("POST", &purge, Some(&owner), Some(json!({"name": "다른 사진"}))).await.status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(server.send("POST", &purge, Some(&owner), Some(name)).await.json(), json!({"deleted": true}));
    assert_eq!(server.send("GET", "/api/trash", Some(&owner), None).await.json(), json!([]));
    assert_eq!(server.send("POST", &format!("/api/trash/{id}/restore"), Some(&owner), None).await.status, StatusCode::NOT_FOUND);
    assert_eq!(server.send("GET", photo["thumbnail"].as_str().unwrap(), Some(&owner), None).await.status, StatusCode::NOT_FOUND);
    assert!(!server.dataPath().join(format!("assets/{id}")).exists());
    server.stop().await;
}

#[tokio::test]
async fn ownersRenameTheirAssetsButNotSamples() {
    let server = startServer!(TestServer::start());
    let owner = server.createVisitor().await;
    let stranger = server.createVisitor().await;
    let photo = server.addPhoto(&owner, "여름 바다", &makePng()).await;
    let rename = format!("/api/assets/{}/rename", photo["id"].as_str().unwrap());
    let renamed = server.send("POST", &rename, Some(&owner), Some(json!({"name": "  가을 바다  "}))).await;
    assert_eq!((renamed.status, renamed.json()["name"].as_str()), (StatusCode::OK, Some("가을 바다")));
    let assets = server.send("GET", "/api/assets", Some(&owner), None).await.json();
    assert!(assets.as_array().unwrap().iter().any(|asset| asset["id"] == photo["id"] && asset["name"] == "가을 바다"));
    let empty = server.send("POST", &rename, Some(&owner), Some(json!({"name": "  "}))).await;
    assert_eq!((empty.status, empty.json()["detail"].as_str()), (StatusCode::UNPROCESSABLE_ENTITY, Some("에셋 이름을 1~60자로 입력해 주세요.")));
    let long = server.send("POST", &rename, Some(&owner), Some(json!({"name": "가".repeat(61)}))).await;
    assert_eq!(long.status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(server.send("POST", &rename, Some(&stranger), Some(json!({"name": "남의 것"}))).await.status, StatusCode::NOT_FOUND);
    let sample = server.send("POST", "/api/assets/pochita/rename", Some(&owner), Some(json!({"name": "새 이름"}))).await;
    assert_eq!(sample.status, StatusCode::FORBIDDEN);
    server.stop().await;
}
