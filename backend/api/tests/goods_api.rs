//! Stage 4 HTTP tests: barcode lookups (own links → catalog → seed →
//! search service), photo searches, linking goods to stickers, goods sent
//! with a new sticker, the catalog management page and the presentation
//! list, and the 410 answers for the admin console that was not ported.

#![allow(non_snake_case)]

mod support;

use axum::http::StatusCode;
use serde_json::{Value, json};
use uuid::Uuid;

use goodmorning_api::repository::CatalogRepository;
use support::{APP_ORIGIN, makePng};

/// What `ml_worker.complete_job` does with a job that carries goods.
async fn completeJobLikeTheWorker(server: &support::TestServer, assetId: &str) {
    let (userId, input): (Uuid, Value) = sqlx::query_as("SELECT user_id, input FROM ml_jobs WHERE input ->> 'asset_id' = $1")
        .bind(assetId).fetch_one(server.pool()).await.unwrap();
    let goods = input["goods"].clone();
    sqlx::query("INSERT INTO stickers(id, kind, name, engine, creator_id, metadata) VALUES($1, 'sticker', $2, 'sam2-gaussian', $3, $4)")
        .bind(assetId).bind(input["name"].as_str()).bind(userId).bind(json!({"engine": "sam2-gaussian", "goods": goods}))
        .execute(server.pool()).await.unwrap();
    sqlx::query("INSERT INTO sticker_ownership(sticker_id, user_id) VALUES($1, $2)").bind(assetId).bind(userId).execute(server.pool()).await.unwrap();
    sqlx::query("INSERT INTO sticker_goods(sticker_id, user_id, gtin, match_method, snapshot) VALUES($1, $2, $3, $4, $5)")
        .bind(assetId).bind(userId).bind(goods["barcode"].as_str()).bind(goods["match_method"].as_str()).bind(&goods)
        .execute(server.pool()).await.unwrap();
    sqlx::query("UPDATE ml_jobs SET state = 'completed', progress = 100, sticker_id = $1 WHERE input ->> 'asset_id' = $1").bind(assetId).execute(server.pool()).await.unwrap();
}

async fn insertVerifiedProduct(server: &support::TestServer, title: &str, gtin: &str, link: Option<&str>) -> Uuid {
    let (productId,): (Uuid,) = sqlx::query_as("INSERT INTO products(title, status) VALUES($1, 'verified') RETURNING id")
        .bind(title).fetch_one(server.pool()).await.unwrap();
    sqlx::query("INSERT INTO product_barcodes(gtin, product_id) VALUES($1, $2)").bind(gtin).bind(productId).execute(server.pool()).await.unwrap();
    if let Some(link) = link {
        sqlx::query("INSERT INTO product_links(product_id, url) VALUES($1, $2)").bind(productId).bind(link).execute(server.pool()).await.unwrap();
    }
    productId
}

#[tokio::test]
async fn barcodeLookupFollowsTheOrderAndRemembersExternalAnswers() {
    let server = startServer!();
    let visitor = server.createVisitor().await;
    let seed = server.send("GET", "/api/goods/barcodes/4521329188485", Some(&visitor), None).await;
    assert_eq!(seed.header("cache-control"), "no-store");
    assert_eq!(seed.json(), json!({"barcode": "04521329188485", "lookup_source": "seed", "item": {
        "title": "등신대 피카츄 인형 스마일", "url": "https://www.apppokemon.com/info/20210319/list.pdf", "source": "포켓몬 공식 상품 목록"}}));
    let badDigit = server.send("GET", "/api/goods/barcodes/4521329188486", Some(&visitor), None).await;
    assert_eq!((badDigit.status, badDigit.detail().as_str()), (StatusCode::UNPROCESSABLE_ENTITY, "바코드 확인 숫자가 맞지 않아요. 다시 읽거나 입력해 주세요."));

    let productId = insertVerifiedProduct(&server, "DB 피카츄", "04521329188485", None).await;
    let catalog = server.send("GET", "/api/goods/barcodes/04521329188485", Some(&visitor), None).await.json();
    assert_eq!((catalog["lookup_source"].as_str(), catalog["item"]["title"].as_str()), (Some("catalog"), Some("DB 피카츄")));
    assert_eq!(catalog["item"]["product_id"], productId.to_string());
    assert!(catalog["item"]["url"].as_str().unwrap().starts_with("https://search.shopping.naver.com/search/all?query="));

    let ownerId: (Uuid,) = sqlx::query_as("SELECT id FROM users WHERE kind = 'visitor'").fetch_one(server.pool()).await.unwrap();
    server.insertSticker("mysticker00001", &[ownerId.0]).await;
    sqlx::query("INSERT INTO sticker_goods(sticker_id, user_id, gtin, match_method, snapshot) VALUES('mysticker00001', $1, '04521329188485', 'manual', '{\"title\": \"내 피카츄\", \"source\": \"직접 연결\"}')")
        .bind(ownerId.0).execute(server.pool()).await.unwrap();
    let personal = server.send("GET", "/api/goods/barcodes/4521329188485", Some(&visitor), None).await.json();
    assert_eq!(personal["lookup_source"], "personal");
    assert_eq!(personal["item"], json!({"title": "내 피카츄", "source": "내가 연결한 굿즈"}));
    let otherVisitor = server.createVisitor().await;
    assert_eq!(server.send("GET", "/api/goods/barcodes/4521329188485", Some(&otherVisitor), None).await.json()["lookup_source"], "catalog");

    let live = server.send("GET", "/api/goods/barcodes/036000291452", Some(&visitor), None).await.json();
    assert_eq!(live["lookup_source"], "upcitemdb_live");
    assert_eq!(live["item"], json!({"id": "upcitemdb-00036000291452", "barcode": "00036000291452", "title": "Test Tissue",
        "url": "https://www.upcitemdb.com/upc/036000291452", "source": "UPCitemdb", "product_image_url": "https://img.shop.com/tissue.jpg"}));
    let confirmation = live["confirmation_search_id"].as_str().unwrap().to_owned();
    let cached = server.send("GET", "/api/goods/barcodes/036000291452", Some(&visitor), None).await.json();
    assert_eq!((cached["lookup_source"].as_str(), cached["confirmation_search_id"].as_str()), (Some("upcitemdb_cached"), Some(confirmation.as_str())));
    assert_eq!(server.fakeRecord.barcodeCalls.lock().unwrap().clone(), vec!["036000291452".to_owned()]);

    let notFound = server.send("GET", "/api/goods/barcodes/96385074", Some(&visitor), None).await.json();
    assert_eq!(notFound, json!({"barcode": "00000096385074", "item": null, "external_lookup": "not_found"}));
    let limited = server.send("GET", "/api/goods/barcodes/8809642670082", Some(&visitor), None).await.json();
    assert_eq!(limited["external_lookup"], "rate_limited");
    std::fs::remove_file(server.dataPath().join("search-service.key")).unwrap();
    let unavailable = server.send("GET", "/api/goods/barcodes/96385074", Some(&visitor), None).await.json();
    assert_eq!(unavailable["external_lookup"], "unavailable");
    server.stop().await;
}

#[tokio::test]
async fn photoSearchRunsInTheBackgroundAndItsCandidateCanBeLinked() {
    let server = startServer!();
    let visitor = server.createVisitor().await;
    let photo = makePng(400, 300);
    let badBox = server.upload("/api/goods/searches", &visitor, &[("photo", Some("p.png"), &photo), ("box", None, b"[0,0,0.01,1]")]).await;
    assert_eq!((badBox.status, badBox.detail().as_str()), (StatusCode::UNPROCESSABLE_ENTITY, "사진에서 굿즈 영역을 선택해 주세요."));
    let started = server.upload("/api/goods/searches", &visitor, &[("photo", Some("p.png"), &photo), ("query", None, "피카츄".as_bytes()), ("box", None, b"[0.1,0.1,0.6,0.9]")]).await;
    assert_eq!(started.status, StatusCode::ACCEPTED, "{}", started.detail());
    assert_eq!(started.json()["state"], "running");
    let searchId = started.json()["id"].as_str().unwrap().to_owned();
    let second = server.upload("/api/goods/searches", &visitor, &[("photo", Some("p.png"), &photo)]).await;
    assert_eq!((second.status, second.detail().as_str()), (StatusCode::TOO_MANY_REQUESTS, "이전에 올린 사진을 검색 중이에요. 결과를 기다려 주세요."));
    let finished = support::waitForSearch(&server, &visitor, &searchId).await;
    assert_eq!((finished["id"].as_str(), finished["state"].as_str()), (Some(searchId.as_str()), Some("completed")));
    assert_eq!(finished["items"][0]["id"], "cand-1");
    assert!(finished["guidance"].as_str().unwrap().starts_with("찾는 굿즈가 없다면"));
    let sent = server.fakeRecord.searchCalls.lock().unwrap()[0].clone();
    assert_eq!(sent["query"], "피카츄");
    let sentJpeg = base64::Engine::decode(&base64::engine::general_purpose::STANDARD, sent["photo"].as_str().unwrap()).unwrap();
    assert_eq!(image::load_from_memory_with_format(&sentJpeg, image::ImageFormat::Jpeg).unwrap().to_rgb8().dimensions(), (200, 240));
    let otherVisitor = server.createVisitor().await;
    assert_eq!(server.send("GET", &format!("/api/goods/searches/{searchId}"), Some(&otherVisitor), None).await.status, StatusCode::NOT_FOUND);

    let ownerId: (Uuid,) = sqlx::query_as("SELECT id FROM users WHERE kind = 'visitor' ORDER BY created_at LIMIT 1").fetch_one(server.pool()).await.unwrap();
    server.insertSticker("searchsticker1", &[ownerId.0]).await;
    let linked = server.send("PUT", "/api/goods/assets/searchsticker1/product", Some(&visitor), Some(json!({"goods_search_id": searchId, "goods_candidate_id": "cand-1"}))).await;
    assert_eq!(linked.status, StatusCode::OK, "{}", linked.detail());
    let goods = &linked.json()["metadata"]["goods"];
    assert_eq!((goods["title"].as_str(), goods["match_method"].as_str()), (Some("후보 굿즈"), Some("user_selected_recommendation")));
    assert!(goods.get("image_data").is_none() && goods.get("similarity").is_none() && goods["confirmed_by_user"] == true);
    let missing = server.send("PUT", "/api/goods/assets/searchsticker1/product", Some(&visitor), Some(json!({"goods_search_id": searchId, "goods_candidate_id": "cand-9"}))).await;
    assert_eq!(missing.detail(), "추천 목록에서 상품을 다시 선택해 주세요.");
    sqlx::query("UPDATE goods_searches SET created_at = now() - interval '2 days'").execute(server.pool()).await.unwrap();
    let expired = server.send("PUT", "/api/goods/assets/searchsticker1/product", Some(&visitor), Some(json!({"goods_search_id": searchId, "goods_candidate_id": "cand-1"}))).await;
    assert_eq!(expired.detail(), "검색 결과가 만료됐어요. 다시 검색해 주세요.");

    let failing = server.upload("/api/goods/searches", &visitor, &[("photo", Some("p.png"), &photo), ("query", None, b"fail")]).await.json();
    let failed = support::waitForSearch(&server, &visitor, failing["id"].as_str().unwrap()).await;
    assert_eq!((failed["state"].as_str(), failed["message"].as_str()), (Some("failed"), Some("검색 서버를 점검하고 있어요.")));
    server.stop().await;
}

#[tokio::test]
async fn linkingGoodsFollowsTheSelectionRules() {
    let server = startServer!();
    let visitor = server.createVisitor().await;
    let ownerId: (Uuid,) = sqlx::query_as("SELECT id FROM users WHERE kind = 'visitor'").fetch_one(server.pool()).await.unwrap();
    let otherVisitor = server.createVisitor().await;
    let otherId: (Uuid,) = sqlx::query_as("SELECT id FROM users WHERE kind = 'visitor' AND id <> $1").bind(ownerId.0).fetch_one(server.pool()).await.unwrap();
    server.insertSticker("linksticker01", &[ownerId.0, otherId.0]).await;
    let path = "/api/goods/assets/linksticker01/product";
    let cases = [
        (json!({"goods_manual_url": "https://evil.example/x"}), "네이버·쿠팡·포켓몬스토어·AmiAmi·가샤폰 등 지원 사이트의 HTTPS 상품 링크를 입력해 주세요."),
        (json!({"goods_manual_url": "http://naver.com/x"}), "HTTPS 상품 링크를 입력해 주세요."),
        (json!({"goods_manual_url": "https://naver.com/x", "goods_search_id": "abc"}), "추천 상품과 직접 링크 중 하나를 선택해 주세요."),
        (json!({"goods_manual_url": "https://naver.com/x", "goods_barcode": "4521329188485"}), "바코드와 함께 저장할 상품명을 입력해 주세요."),
        (json!({"goods_barcode": "4521329188485", "goods_candidate_id": "x"}), "바코드 상품과 사진 후보 중 하나를 선택해 주세요."),
        (json!({"goods_barcode": "8809642670082"}), "이 바코드에 연결된 상품을 다시 확인해 주세요."),
        (json!({"goods_barcode": "123"}), "바코드 숫자 8자리 또는 12~14자리를 확인해 주세요."),
        (json!({"goods_other": "x"}), "입력한 내용을 확인해 주세요."),
    ];
    for (body, message) in cases {
        let reply = server.send("PUT", path, Some(&visitor), Some(body.clone())).await;
        assert_eq!((reply.status, reply.detail().as_str()), (StatusCode::UNPROCESSABLE_ENTITY, message), "{body}");
    }
    let manual = server.send("PUT", path, Some(&visitor), Some(json!({"goods_manual_url": " https://smartstore.naver.com/a/products/9 "}))).await.json();
    assert_eq!(manual["metadata"]["engine"], "sam2-gaussian");
    let goods = &manual["metadata"]["goods"];
    assert_eq!((goods["title"].as_str(), goods["source"].as_str(), goods["url"].as_str()), (Some("직접 연결한 굿즈"), Some("직접 연결"), Some("https://smartstore.naver.com/a/products/9")));
    let assets = server.send("GET", "/api/assets", Some(&visitor), None).await.json();
    let mine = assets.as_array().unwrap().iter().find(|asset| asset["id"] == "linksticker01").unwrap().clone();
    assert_eq!(mine["metadata"]["goods"]["title"], "직접 연결한 굿즈");
    let theirs = server.send("GET", "/api/assets", Some(&otherVisitor), None).await.json();
    let theirs = theirs.as_array().unwrap().iter().find(|asset| asset["id"] == "linksticker01").unwrap().clone();
    assert!(theirs["metadata"].get("goods").is_none(), "another owner does not see my goods");

    let barcode = server.send("PUT", path, Some(&visitor), Some(json!({"goods_barcode": "4521329188485"}))).await.json();
    assert_eq!((barcode["metadata"]["goods"]["barcode"].as_str(), barcode["metadata"]["goods"]["match_method"].as_str()), (Some("04521329188485"), Some("manual")));
    let gtin: (String,) = sqlx::query_as("SELECT gtin FROM sticker_goods WHERE sticker_id = 'linksticker01'").fetch_one(server.pool()).await.unwrap();
    assert_eq!(gtin.0, "04521329188485");
    let unlinked = server.send("PUT", path, Some(&visitor), Some(json!({}))).await.json();
    assert!(unlinked["metadata"].get("goods").is_none());
    let missing = server.send("PUT", "/api/goods/assets/nosuchsticker/product", Some(&visitor), Some(json!({}))).await;
    assert_eq!((missing.status, missing.detail().as_str()), (StatusCode::NOT_FOUND, "수정할 수 있는 스티커를 찾지 못했어요."));
    server.stop().await;
}

#[tokio::test]
async fn stickerGoodsAreResolvedWhenQueuedAndStoredByTheWorker() {
    let server = startServer!();
    let visitor = server.createVisitor().await;
    let photo = makePng(96, 64);
    let refused = server.upload("/api/stickers", &visitor, &[("photo", Some("p.png"), &photo), ("name", None, "키링".as_bytes()), ("goods_barcode", None, b"8809642670082")]).await;
    assert_eq!((refused.status, refused.detail().as_str()), (StatusCode::UNPROCESSABLE_ENTITY, "이 바코드에 연결된 상품을 다시 확인해 주세요."));
    let queued = server.upload("/api/stickers", &visitor, &[("photo", Some("p.png"), &photo), ("name", None, "피카츄 키링".as_bytes()), ("goods_barcode", None, b"4521329188485")]).await;
    assert_eq!(queued.status, StatusCode::ACCEPTED, "{}", queued.detail());
    let assetId = queued.json()["id"].as_str().unwrap().to_owned();
    let (input,): (Value,) = sqlx::query_as("SELECT input FROM ml_jobs WHERE input ->> 'asset_id' = $1").bind(&assetId).fetch_one(server.pool()).await.unwrap();
    assert_eq!((input["goods"]["title"].as_str(), input["goods"]["barcode"].as_str()), (Some("등신대 피카츄 인형 스마일"), Some("04521329188485")));
    assert_eq!(input["goods"]["match_method"], "manual");
    let plain = server.upload("/api/stickers", &visitor, &[("photo", Some("p.png"), &photo), ("name", None, "그냥 키링".as_bytes())]).await.json();
    let (plainInput,): (Value,) = sqlx::query_as("SELECT input FROM ml_jobs WHERE input ->> 'asset_id' = $1").bind(plain["id"].as_str()).fetch_one(server.pool()).await.unwrap();
    assert_eq!(plainInput["goods"], json!({}));

    completeJobLikeTheWorker(&server, &assetId).await;
    let assets = server.send("GET", "/api/assets", Some(&visitor), None).await.json();
    let sticker = assets.as_array().unwrap().iter().find(|asset| asset["id"] == assetId.as_str()).unwrap().clone();
    assert_eq!(sticker["metadata"]["goods"]["barcode"], "04521329188485");
    let personal = server.send("GET", "/api/goods/barcodes/4521329188485", Some(&visitor), None).await.json();
    assert_eq!((personal["lookup_source"].as_str(), personal["item"]["source"].as_str()), (Some("personal"), Some("내가 연결한 굿즈")));
    server.stop().await;
}

#[tokio::test]
async fn catalogManagersSaveRetireAndThePresentationListsVerifiedProducts() {
    let server = startServer!();
    let manager = server.insertMember("관리자", true, None).await;
    let visitor = server.createVisitor().await;
    let visitorAccess = server.send("POST", "/api/admin/catalog/access", Some(&visitor), None).await;
    assert_eq!((visitorAccess.status, visitorAccess.detail().as_str()), (StatusCode::FORBIDDEN, "소셜 로그인 후 상품 관리를 이용해 주세요."));
    assert_eq!(server.send("POST", "/api/admin/catalog/access", Some(&manager.token), None).await.json(), json!({"allowed": false}));
    let refused = server.send("POST", "/api/admin/catalog/list", Some(&manager.token), Some(json!({}))).await;
    assert_eq!((refused.status, refused.detail().as_str()), (StatusCode::FORBIDDEN, "이 계정에는 상품 관리 권한이 없어요."));
    assert!(CatalogRepository::new(server.pool()).grantCatalogAdmin(manager.publicId).await.unwrap());
    let sameHost = server.sendWith("POST", "/api/admin/catalog/access", Some(&manager.token), "http://api.test", "application/json", Vec::new()).await;
    assert_eq!((sameHost.status, sameHost.detail().as_str()), (StatusCode::FORBIDDEN, "등록된 굿모닝 웹에서 요청해 주세요."));
    assert_eq!(server.send("POST", "/api/admin/catalog/access", Some(&manager.token), None).await.json(), json!({"allowed": true}));

    let newProduct = json!({"name": " 반달이 가방걸이 ", "maker": "국립공원공단", "barcode": "8809642670075", "url": "https://www.koreannet.or.kr/x", "state": "verified"});
    let saved = server.send("POST", "/api/admin/catalog/save", Some(&manager.token), Some(newProduct.clone())).await;
    assert_eq!(saved.status, StatusCode::OK, "{}", saved.detail());
    let saved = saved.json();
    assert_eq!((saved["name"].as_str(), saved["barcode"].as_str(), saved["version"].as_i64(), saved["variants"].as_i64()), (Some("반달이 가방걸이"), Some("08809642670075"), Some(1), Some(1)));
    let variantId = saved["variant_id"].as_str().unwrap().to_owned();
    assert_eq!(server.send("POST", "/api/admin/catalog/save", Some(&manager.token), Some(newProduct.clone())).await.status, StatusCode::CONFLICT);
    let mut withVersion = newProduct.clone();
    withVersion["version"] = json!(1);
    withVersion["barcode"] = json!("4521329181264");
    assert_eq!(server.send("POST", "/api/admin/catalog/save", Some(&manager.token), Some(withVersion)).await.detail(), "신규 상품에는 이전 버전을 지정할 수 없어요.");
    let badLink = json!({"name": "x", "barcode": "4521329181264", "url": "https://evil.example/x"});
    assert_eq!(server.send("POST", "/api/admin/catalog/save", Some(&manager.token), Some(badLink)).await.status, StatusCode::UNPROCESSABLE_ENTITY);
    let unknownField = json!({"name": "x", "barcode": "4521329181264", "price": 1});
    assert_eq!(server.send("POST", "/api/admin/catalog/save", Some(&manager.token), Some(unknownField)).await.status, StatusCode::UNPROCESSABLE_ENTITY);

    let edit = json!({"variant_id": variantId, "version": 1, "name": "반달이 키링", "barcode": "8809642670075", "state": "verified"});
    let edited = server.send("POST", "/api/admin/catalog/save", Some(&manager.token), Some(edit.clone())).await.json();
    assert_eq!((edited["name"].as_str(), edited["version"].as_i64(), edited["url"].as_str()), (Some("반달이 키링"), Some(2), Some("")));
    let stale = server.send("POST", "/api/admin/catalog/save", Some(&manager.token), Some(edit)).await;
    assert_eq!((stale.status, stale.detail().as_str()), (StatusCode::CONFLICT, "다른 곳에서 수정되었어요. 목록을 새로 불러온 뒤 다시 수정해 주세요."));

    let listed = server.send("POST", "/api/admin/catalog/list", Some(&manager.token), Some(json!({"query": "반달"}))).await.json();
    assert_eq!((listed["items"].as_array().unwrap().len(), listed["more"].as_bool()), (1, Some(false)));
    let presentation = server.send("GET", "/api/presentation/catalog", None, None).await.json();
    assert_eq!((presentation["verified_total"].as_i64(), presentation["verified"][0]["title"].as_str()), (Some(1), Some("반달이 키링")));
    assert_eq!(presentation["seed"].as_array().unwrap().len(), 23);

    let wrongName = server.send("POST", "/api/admin/catalog/retire", Some(&manager.token), Some(json!({"variant_id": variantId, "version": 2, "confirm_name": "다른 이름"}))).await;
    assert_eq!(wrongName.detail(), "삭제할 상품명을 정확히 입력해 주세요.");
    let retired = server.send("POST", "/api/admin/catalog/retire", Some(&manager.token), Some(json!({"variant_id": variantId, "version": 2, "confirm_name": "반달이 키링"}))).await;
    assert_eq!(retired.json(), json!({"retired": true}));
    assert_eq!(server.send("POST", "/api/admin/catalog/list", Some(&manager.token), Some(json!({}))).await.json()["items"], json!([]));
    let withRetired = server.send("POST", "/api/admin/catalog/list", Some(&manager.token), Some(json!({"include_retired": true}))).await.json();
    assert_eq!(withRetired["items"][0]["state"], "retired");
    assert_eq!(server.send("GET", "/api/presentation/catalog", None, None).await.json()["verified_total"], 0);
    let history: Vec<(String,)> = sqlx::query_as("SELECT action FROM product_history ORDER BY id").fetch_all(server.pool()).await.unwrap();
    assert_eq!(history.into_iter().map(|(action,)| action).collect::<Vec<_>>(), vec!["create", "update", "retire"]);
    server.stop().await;
}

#[tokio::test]
async fn unportedAdminConsoleAnswersGone() {
    let server = startServer!();
    let member = server.insertMember("관리자", true, None).await;
    for (method, path) in [("GET", "/api/admin/summary"), ("POST", "/api/admin/query"), ("POST", "/api/admin/remote/request"),
        ("GET", "/api/admin/remote/status"), ("POST", "/api/admin/approvals/grant"), ("GET", "/api/admin/approvals/status"),
        ("POST", "/api/admin/catalog-enrollment/approve"), ("POST", "/api/admin/catalog/enroll")] {
        let reply = server.send(method, path, Some(&member.token), Some(json!({}))).await;
        assert_eq!((reply.status, reply.detail().as_str()), (StatusCode::GONE, "이 관리 기능은 서버 PC의 DB 도구를 사용해 주세요."), "{method} {path}");
        assert_eq!(reply.header("cache-control"), "no-store");
    }
    let fromOtherSite = server.sendWith("POST", "/api/admin/query", None, "https://evil.example", "application/json", Vec::new()).await;
    assert_eq!(fromOtherSite.status, StatusCode::FORBIDDEN);
    assert_eq!(APP_ORIGIN, "https://niraaah.github.io");
    server.stop().await;
}
