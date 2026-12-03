//! Stage 4 HTTP tests: social login against a stand-in provider, signup,
//! visitor promotion, rate limit, profile, logout and withdrawal.

#![allow(non_snake_case)]

mod support;

use axum::http::StatusCode;
use base64::Engine as _;
use serde_json::{Value, json};
use uuid::Uuid;

use goodmorning_api::service::account_erasure::maintainAccounts;
use support::{APP_ORIGIN, POLICY, makePng};

fn profileBody(nickname: &str, signupToken: &str, keepGuest: bool) -> Value {
    json!({
        "signup_token": signupToken, "keep_guest": keepGuest, "nickname": nickname,
        "photo": base64::engine::general_purpose::STANDARD.encode(makePng(300, 200)), "remove_photo": false,
        "terms": true, "privacy": true, "age14": true, "policy_version": POLICY,
    })
}

#[tokio::test]
async fn providersAndLegalNoticeArePublic() {
    let server = startServer!();
    let providers = server.send("GET", "/auth/providers", None, None).await;
    assert_eq!(providers.status, StatusCode::OK);
    assert_eq!(providers.json()["google"], json!({"enabled": true, "callback_url": "https://niraaah.github.io/GoodMorNing/auth/google.html"}));
    assert_eq!(providers.json()["naver"]["enabled"], true);
    assert!(!providers.bytes.windows(6).any(|window| window == b"secret"), "secrets never leave the server");
    assert_eq!(providers.header("cache-control"), "no-store");
    let legal = server.send("GET", "/auth/legal", None, None).await.json();
    assert_eq!((legal["version"].as_str(), legal["operator"].as_str()), (Some(POLICY), Some("Team GoodGeeks")));
    assert_eq!(legal["contact"], "goodgeeks.info@gmail.com");
    assert!(legal["terms"].as_str().unwrap().len() > 100 && legal["privacy"].as_str().unwrap().len() > 100);
    assert_eq!(server.send("POST", "/auth/apple/start", None, Some(json!({}))).await.status, StatusCode::NOT_FOUND);
    server.stop().await;
}

#[tokio::test]
async fn existingIdentitySignsInOnceAndOnlyFromTheAppOrigin() {
    let server = startServer!();
    let member = server.insertMember("기존 회원", true, Some(("google", "g-100"))).await;
    let started = server.send("POST", "/auth/google/start", None, Some(json!({}))).await.json();
    let authorizeUrl = started["authorize_url"].as_str().unwrap();
    assert!(authorizeUrl.contains("/oauth/google/authorize?response_type=code&client_id=google-client"), "{authorizeUrl}");
    assert!(authorizeUrl.contains("scope=openid") && !authorizeUrl.contains("secret"));
    assert_eq!(started["state"].as_str().unwrap().len(), 43);
    let stored: (i64,) = sqlx::query_as("SELECT count(*) FROM oauth_attempts WHERE length(state_hash) = 32").fetch_one(server.pool()).await.unwrap();
    assert_eq!(stored.0, 1);

    let finish = json!({"state": started["state"], "verifier": started["verifier"], "code": "code-g-100"});
    let completed = server.send("POST", "/auth/google/complete", None, Some(finish.clone())).await;
    assert_eq!(completed.status, StatusCode::OK, "{}", completed.detail());
    assert_eq!(completed.json()["guest_promoted"], false);
    let token = completed.json()["token"].as_str().unwrap().to_owned();
    assert!(token.starts_with("member.") && token.len() == 50);
    assert_eq!(server.findSessionUser(&token).await, Some(member.userId));
    let me = server.send("GET", "/auth/me", Some(&token), None).await.json();
    assert_eq!(me, json!({"kind": "member", "name": "기존 회원", "profile_ready": true, "has_avatar": false, "provider": "google", "profile_created": true}));

    let reused = server.send("POST", "/auth/google/complete", None, Some(finish)).await;
    assert_eq!((reused.status, reused.detail().as_str()), (StatusCode::BAD_REQUEST, "로그인 요청이 만료되었어요. 앱에서 다시 시작해 주세요."));
    let foreign = server.sendWith("POST", "/auth/google/start", None, "http://api.test", "application/json", b"{}".to_vec()).await;
    assert_eq!((foreign.status, foreign.detail().as_str()), (StatusCode::BAD_REQUEST, "공개 웹 주소에서 소셜 로그인을 이용해 주세요."));
    let unknownField = server.send("POST", "/auth/google/start", None, Some(json!({"extra": 1}))).await;
    assert_eq!(unknownField.status, StatusCode::UNPROCESSABLE_ENTITY);
    let badCode = server.send("POST", "/auth/google/start", None, Some(json!({}))).await.json();
    let failed = server.send("POST", "/auth/google/complete", None, Some(json!({"state": badCode["state"], "verifier": badCode["verifier"], "code": "wrong"}))).await;
    assert_eq!((failed.status, failed.detail().as_str()), (StatusCode::BAD_GATEWAY, "소셜 로그인을 확인하지 못했어요. 앱에서 다시 시도해 주세요."));
    server.stop().await;
}

#[tokio::test]
async fn newIdentityRegistersWithProfileAndAvatar() {
    let server = startServer!();
    let completed = server.loginAt("kakao", "424242", None).await;
    assert_eq!(completed.status, StatusCode::OK, "{}", completed.detail());
    let signupToken = completed.json()["signup_token"].as_str().unwrap().to_owned();
    assert_eq!((signupToken.len(), completed.json()["expires_in"].as_i64()), (43, Some(600)));
    let users: (i64,) = sqlx::query_as("SELECT count(*) FROM users WHERE kind = 'member'").fetch_one(server.pool()).await.unwrap();
    assert_eq!(users.0, 0, "no account before consent");

    let mut noConsent = profileBody("새 수집가님", &signupToken, false);
    noConsent["terms"] = json!(false);
    let refused = server.send("POST", "/auth/register", None, Some(noConsent)).await;
    assert_eq!((refused.status, refused.detail().as_str()), (StatusCode::UNPROCESSABLE_ENTITY, "현재 약관·개인정보 안내와 만 14세 이상 여부를 확인해 주세요."));
    let badName = server.send("POST", "/auth/register", None, Some(profileBody("나쁜!이름", &signupToken, false))).await;
    assert_eq!(badName.detail(), "닉네임은 글자·숫자·공백·._-를 사용해 2~20자로 정해 주세요.");
    let otherOrigin = server.sendWith("POST", "/auth/register", None, "http://api.test", "application/json", profileBody("수집가", &signupToken, false).to_string().into_bytes()).await;
    assert_eq!((otherOrigin.status, otherOrigin.detail().as_str()), (StatusCode::BAD_REQUEST, "가입 요청이 만료되었어요. 다시 로그인해 주세요."));

    let registered = server.send("POST", "/auth/register", None, Some(profileBody(" 수집가 Ｋ ", &signupToken, false))).await;
    assert_eq!(registered.status, StatusCode::OK, "{}", registered.detail());
    assert_eq!(registered.json()["guest_promoted"], false);
    let token = registered.json()["token"].as_str().unwrap().to_owned();
    let me = server.send("GET", "/auth/me", Some(&token), None).await.json();
    assert_eq!(me, json!({"kind": "member", "name": "수집가 K", "profile_ready": true, "has_avatar": true, "provider": "kakao", "profile_created": true}));
    let avatar = server.send("GET", "/auth/avatar", Some(&token), None).await;
    assert_eq!((avatar.status, avatar.header("content-type").as_str()), (StatusCode::OK, "image/jpeg"));
    assert_eq!(image::load_from_memory(&avatar.bytes).unwrap().to_rgb8().dimensions(), (256, 256));
    assert_eq!(server.send("GET", "/api/notebook/books", Some(&token), None).await.status, StatusCode::OK);
    let again = server.send("POST", "/auth/register", None, Some(profileBody("수집가", &signupToken, false))).await;
    assert_eq!(again.status, StatusCode::BAD_REQUEST, "a ticket is used once");
    let secondLogin = server.loginAt("kakao", "424242", None).await;
    assert!(secondLogin.json()["token"].as_str().is_some(), "the identity now signs in directly");

    let cancelled = server.loginAt("naver", "n-cancel", None).await.json();
    let cancel = server.send("POST", "/auth/register/cancel", None, Some(json!({"signup_token": cancelled["signup_token"]}))).await;
    assert_eq!(cancel.json(), json!({"cancelled": true}));
    let afterCancel = server.send("POST", "/auth/register", None, Some(profileBody("수집가", cancelled["signup_token"].as_str().unwrap(), false))).await;
    assert_eq!(afterCancel.status, StatusCode::BAD_REQUEST);
    server.stop().await;
}

#[tokio::test]
async fn keepingTheVisitorPromotesItsCollectionAndBlocksItsToken() {
    let server = startServer!();
    let visitorToken = server.createVisitor().await;
    let created = server.send("POST", "/api/notebook/books", Some(&visitorToken), Some(json!({"title": "방문자 다이어리"}))).await;
    assert_eq!(created.status, StatusCode::CREATED);
    let completed = server.loginAt("naver", "naver-77", Some(&visitorToken)).await.json();
    let registered = server.send("POST", "/auth/register", Some(&visitorToken), Some(profileBody("승격 회원", completed["signup_token"].as_str().unwrap(), true))).await;
    assert_eq!(registered.status, StatusCode::OK, "{}", registered.detail());
    assert_eq!(registered.json()["guest_promoted"], true);
    let memberToken = &registered.json()["token"].as_str().unwrap().to_owned();
    let books = server.send("GET", "/api/notebook/books", Some(memberToken), None).await.json();
    assert!(books.as_array().unwrap().iter().any(|book| book["title"] == "방문자 다이어리"), "{books}");
    let oldVisitor = server.send("GET", "/auth/me", Some(&visitorToken), None).await;
    assert_eq!(oldVisitor.status, StatusCode::UNAUTHORIZED);
    let retired: (i64,) = sqlx::query_as("SELECT count(*) FROM retired_visitors WHERE expires_at > now() + interval '30 days'").fetch_one(server.pool()).await.unwrap();
    assert_eq!(retired.0, 1);

    let otherVisitor = server.createVisitor().await;
    let separate = server.loginAt("google", "g-separate", Some(&otherVisitor)).await.json();
    let notKept = server.send("POST", "/auth/register", None, Some(profileBody("새 회원", separate["signup_token"].as_str().unwrap(), false))).await;
    assert_eq!(notKept.json()["guest_promoted"], false);
    assert_eq!(server.send("GET", "/auth/me", Some(&otherVisitor), None).await.json()["kind"], "guest");
    server.stop().await;
}

#[tokio::test]
async fn loginStartsAreLimitedPerClient() {
    let server = startServer!();
    for _ in 0..30 {
        assert_eq!(server.send("POST", "/auth/kakao/start", None, Some(json!({}))).await.status, StatusCode::OK);
    }
    let limited = server.send("POST", "/auth/kakao/start", None, Some(json!({}))).await;
    assert_eq!((limited.status, limited.detail().as_str()), (StatusCode::TOO_MANY_REQUESTS, "로그인 요청이 많아요. 10분 뒤 다시 시도해 주세요."));
    sqlx::query("UPDATE oauth_attempts SET expires_at = now() - interval '1 second'").execute(server.pool()).await.unwrap();
    assert_eq!(server.send("POST", "/auth/kakao/start", None, Some(json!({}))).await.status, StatusCode::OK);
    server.stop().await;
}

#[tokio::test]
async fn profileChangesAndLogout() {
    let server = startServer!();
    let member = server.insertMember("원래 이름", true, Some(("google", "g-profile"))).await;
    let visitor = server.createVisitor().await;
    let visitorProfile = server.send("POST", "/auth/profile", Some(&visitor), Some(json!({"nickname": "방문자"}))).await;
    assert_eq!((visitorProfile.status, visitorProfile.detail().as_str()), (StatusCode::FORBIDDEN, "소셜 로그인 후 이용해 주세요."));
    let renamed = server.send("POST", "/auth/profile", Some(&member.token), Some(json!({"nickname": "바뀐 이름"}))).await;
    assert_eq!(renamed.json(), json!({"saved": true}), "consent is not asked again for a current profile");
    let both = server.send("POST", "/auth/profile", Some(&member.token), Some(json!({"nickname": "바뀐 이름", "photo": "AAAA", "remove_photo": true}))).await;
    assert_eq!(both.detail(), "사진 변경 방법을 하나만 선택해 주세요.");
    let badPhoto = server.send("POST", "/auth/profile", Some(&member.token), Some(json!({"nickname": "바뀐 이름", "photo": "R0lGODlh"}))).await;
    assert_eq!(badPhoto.detail(), "2MB 이하의 JPG·PNG·WebP 정지 사진을 선택해 주세요.");
    let tooLarge = server.sendWith("POST", "/auth/profile", Some(&member.token), APP_ORIGIN, "application/json", vec![b' '; 2_900_001]).await;
    assert_eq!((tooLarge.status, tooLarge.detail().as_str()), (StatusCode::PAYLOAD_TOO_LARGE, "사진은 2MB 이하로 선택해 주세요."));
    assert_eq!(server.send("GET", "/auth/avatar", Some(&member.token), None).await.status, StatusCode::NOT_FOUND);
    assert_eq!(server.send("GET", "/auth/me", Some(&member.token), None).await.json()["name"], "바뀐 이름");

    sqlx::query("INSERT INTO presence_marks(user_id, started_at) VALUES($1, now())").bind(member.userId).execute(server.pool()).await.unwrap();
    let loggedOut = server.send("POST", "/auth/logout", Some(&member.token), None).await;
    assert_eq!(loggedOut.json(), json!({"ok": true}));
    assert_eq!(server.send("GET", "/auth/me", Some(&member.token), None).await.status, StatusCode::UNAUTHORIZED);
    let marks: (i64,) = sqlx::query_as("SELECT count(*) FROM presence_marks").fetch_one(server.pool()).await.unwrap();
    assert_eq!(marks.0, 0, "radar presence stops on logout");
    assert_eq!(server.send("POST", "/auth/logout", Some(&visitor), None).await.json(), json!({"ok": true}));
    server.stop().await;
}

#[tokio::test]
async fn withdrawalErasesTheMemberAndUnlinksTheProvider() {
    let server = startServer!();
    let completed = server.loginAt("google", "g-leaving", None).await.json();
    let registered = server.send("POST", "/auth/register", None, Some(profileBody("떠나는 회원", completed["signup_token"].as_str().unwrap(), false))).await.json();
    let token = registered["token"].as_str().unwrap().to_owned();
    let userId = server.findSessionUser(&token).await.unwrap();
    let photo = server.upload("/api/photos", &token, &[("photo", Some("p.png"), &makePng(64, 64)), ("name", None, "여름".as_bytes())]).await.json();
    let photoId = photo["id"].as_str().unwrap().to_owned();
    assert!(server.dataPath().join("assets").join(&photoId).is_dir());
    let otherMember = server.insertMember("남는 회원", true, None).await;
    server.insertSticker("sharedsticker01", &[userId, otherMember.userId]).await;
    let jobId = Uuid::new_v4();
    sqlx::query("INSERT INTO ml_jobs(id, user_id, kind, state, input) VALUES($1, $2, 'sticker', 'queued', '{}')").bind(jobId).bind(userId).execute(server.pool()).await.unwrap();

    let busy = server.send("POST", "/auth/delete", Some(&token), Some(json!({"confirmation": "떠나는 회원", "acknowledged": true}))).await;
    assert_eq!((busy.status, busy.detail().as_str()), (StatusCode::CONFLICT, "진행 중인 스티커·검색 작업이 끝난 뒤 탈퇴해 주세요."));
    sqlx::query("UPDATE ml_jobs SET state = 'failed' WHERE id = $1").bind(jobId).execute(server.pool()).await.unwrap();
    let wrong = server.send("POST", "/auth/delete", Some(&token), Some(json!({"confirmation": "회원탈퇴", "acknowledged": true}))).await;
    assert_eq!((wrong.status, wrong.detail().as_str()), (StatusCode::UNPROCESSABLE_ENTITY, "삭제 안내를 확인하고 확인 문구를 정확히 입력해 주세요."));

    let deleted = server.send("POST", "/auth/delete", Some(&token), Some(json!({"confirmation": "떠나는 회원", "acknowledged": true}))).await;
    assert_eq!(deleted.status, StatusCode::OK, "{}", deleted.detail());
    assert_eq!(deleted.json(), json!({"deleted": true, "pending": false, "provider_unlinked": true, "message": "탈퇴했어요. 관리 백업은 최대 7일 뒤 삭제돼요."}));
    assert!(server.fakeRecord.revokedTokens.lock().unwrap().iter().any(|body| body.contains("token=at-g-leaving")));
    let remaining: (i64, i64, i64) = sqlx::query_as(
        "SELECT (SELECT count(*) FROM users WHERE id = $1), (SELECT count(*) FROM auth_identities), (SELECT count(*) FROM stickers WHERE id = $2)",
    ).bind(userId).bind(&photoId).fetch_one(server.pool()).await.unwrap();
    assert_eq!(remaining, (0, 0, 0));
    assert!(!server.dataPath().join("assets").join(&photoId).exists(), "files only they owned are erased");
    assert!(server.dataPath().join("assets/sharedsticker01").is_dir(), "a sticker someone else owns stays");
    assert_eq!(server.send("GET", "/auth/me", Some(&token), None).await.status, StatusCode::UNAUTHORIZED);
    let fresh = server.loginAt("google", "g-leaving", None).await.json();
    assert!(fresh["signup_token"].is_string(), "the identity is free again");
    server.stop().await;
}

#[tokio::test]
async fn pendingErasureIsRetriedByMaintenance() {
    let server = startServer!();
    let member = server.insertMember("미완성", false, Some(("kakao", "k-pending"))).await;
    let refused = server.send("POST", "/auth/delete", Some(&member.token), Some(json!({"confirmation": "미완성", "acknowledged": true}))).await;
    assert_eq!(refused.status, StatusCode::UNPROCESSABLE_ENTITY, "without a profile the word is 회원탈퇴");
    sqlx::query("UPDATE users SET deleting = true WHERE id = $1").bind(member.userId).execute(server.pool()).await.unwrap();
    assert_eq!(server.send("GET", "/auth/me", Some(&member.token), None).await.status, StatusCode::UNAUTHORIZED);
    let backups = server.dataPath().join("backups");
    std::fs::create_dir_all(&backups).unwrap();
    std::fs::write(backups.join("fresh.dump"), b"x").unwrap();
    sqlx::query("INSERT INTO sessions(token_hash, user_id, expires_at, revoked_at) VALUES(decode(repeat('ab', 32), 'hex'), $1, now() + interval '1 day', now() - interval '2 days')")
        .bind(server.insertMember("다른", true, None).await.userId).execute(server.pool()).await.unwrap();
    maintainAccounts(&server.appState).await.unwrap();
    let left: (i64, i64) = sqlx::query_as("SELECT (SELECT count(*) FROM users WHERE id = $1), (SELECT count(*) FROM sessions WHERE revoked_at IS NOT NULL)")
        .bind(member.userId).fetch_one(server.pool()).await.unwrap();
    assert_eq!(left, (0, 0));
    assert!(backups.join("fresh.dump").exists(), "recent backups stay");
    server.stop().await;
}
