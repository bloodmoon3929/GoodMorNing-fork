# 백엔드 Rust 전환 설계서

작성 2026-12-04 · 대상: 굿모닝 백엔드 개발자

## 1. 목표와 범위

- Python(FastAPI) API를 **Rust(axum + PostgreSQL)** 로 옮겼습니다(5단계에서 Python API 삭제).
- **AI 처리(SAM 2.1 누끼, YOLO 깊이, 볼록 스티커 GLB 생성)와 상품 사진 검색·크롤러는 Python에 남깁니다.** 이 부분은 PyTorch·ONNX·Playwright 생태계에 묶여 있어 옮길 이득이 없습니다.
- 서버는 계속 **Windows PC**에서 운영합니다(GPU 추론 때문). 켜기·끄기·업데이트는 저장소 루트의 `GoodMorning-Server.cmd` 메뉴로 합니다.
- Flutter 앱(`frontend/`)은 **바꾸지 않습니다.** Rust API는 지금과 같은 주소·요청·응답 형식(아래 6장)을 그대로 제공합니다.
- DB는 새 구조(`backend/db/migrations/`)로 새로 만들고, 기존 데이터는 이전 도구로 옮깁니다(8장).

## 2. 저장소 구조

```text
GoodMorNing/
├─ frontend/                 Flutter Web 앱 (GitHub Pages)
├─ backend/
│  ├─ api/                   Rust API (새로 작성, 이 설계서의 대상)
│  ├─ server/                Python: AI 워커(ml_worker.py, SAM 2.1·YOLO·GLB)와 상품 검색·크롤러(goods/)
│  ├─ scripts/               Windows 운영 스크립트(control·start·stop·switch-to-rust)·빌드·검증 도구
│  ├─ containers/            검색 격리 컨테이너, Linux용 Rust API 이미지
│  └─ db/                    SQL: migrations(스키마, `goodmorning-api migrate`가 순서대로 적용), grants.sql(실행 권한)
└─ GoodMorning-Server.cmd    서버 관리 메뉴
```

## 3. Rust API 계층 (MVVM)

요청 하나는 아래 순서로만 흐릅니다. 위 계층은 아래 계층만 부르고, 거꾸로는 부르지 않습니다.

| 계층 | 폴더 | 역할 | 하지 않는 것 |
|---|---|---|---|
| View (Controller) | `src/controller/` | HTTP 경로, 요청 해석, 응답 JSON 만들기 | 비즈니스 규칙, SQL |
| ViewModel (Service) | `src/service/` | 규칙 검사(개수·길이·권한), 여러 Repository 조합 | HTTP·SQL 세부 |
| Model | `src/model/` | 도메인 데이터(사용자, 다이어리, 장, 금고…) | 입출력 |
| Repository | `src/repository/` | PostgreSQL 읽기·쓰기 | 규칙 판단 |
| Constant | `src/constant/` | 안내 문구·한도·키 이름 등 모든 문자열과 숫자 | – |

공통: `src/config/`(설정 읽기), `src/error.rs`(오류 → `{"detail": "..."}` 응답), `src/state.rs`(DB 풀과 설정 공유).

## 4. 코딩 규칙

이 규칙은 `backend/api` 전체에 적용합니다.

1. **필드는 모두 private.** 다른 모듈은 getter(`getTitle()`)와 의미 있는 setter(`renameTitle()`, `changeDoorColor()`, `markTrashed()`)로만 접근합니다. `setX` 같은 기계적인 이름은 쓰지 않습니다.
2. **바뀌지 않는 값은 상수**(`const`)로 둡니다.
3. **문자열과 매직넘버는 enum으로 관리**합니다. 예: `ErrorMessage::PageTooLarge.getText()`, `Limit::PageItems.getValue()`. 코드 본문에 한국어 문구나 `60`, `24` 같은 숫자를 직접 쓰지 않습니다.
4. **내부에서만 쓰는 함수는 private**(`pub` 없이)입니다.
5. **이름은 길어도 뜻이 드러나게** 짓습니다. 함수는 *동사(소문자)+명사(대문자 시작)* (`loadBooks`, `appendPage`, `verifyVisitorToken`), 변수는 *명사(소문자)+명사(대문자 시작)* (`pageCount`, `ownerId`)입니다. Rust 기본 규칙(snake_case)과 다르므로 크레이트 맨 위에 `#![allow(non_snake_case)]`를 둡니다.
6. **메서드는 15줄 미만**입니다. 길어지면 private 함수로 나눕니다.
7. **`else` 금지.** 조기 반환(`return`), `?`, `match`, `let ... else`가 아닌 `if ... { return }` 패턴을 씁니다.

## 5. 데이터베이스 (`backend/db/migrations/0001_core.sql`)

| 영역 | 표 | 핵심 |
|---|---|---|
| 사용자 | `users`, `auth_identities`, `sessions`, `retired_visitors`, `oauth_attempts` | 방문자·회원 통합. `legacy_owner`로 기존 방문자 토큰 호환. 세션은 해시만 저장, 7일 만료·24시간 미사용 만료 |
| 스티커 | `stickers`, `sticker_ownership`, `sticker_goods` | 스티커는 한 번만 저장하고 **소유는 별도 표** → 공유·선물 가능. 휴지통은 `trashed_at`(7일 뒤 00:00 정리) |
| AI 작업 | `ml_jobs` | Rust가 넣고 Python 워커가 처리하는 작업 대기열 |
| 다이어리 | `diaries`, `diary_pages`, `safes`, `page_files` | 권별 다이어리, 장(JSONB 본문, 스티커 60·사진 100 한도), 홈 금고 |
| 공개·교류 | `diary_shares`, `guestbook`, `diary_visits` | **다이어리별** 공개 범위: 친구 / 레이더 / 훔쳐보기 각각 켜고 끔. 방명록·방문도 다이어리 단위 |
| 친구 | `friendships`, `messages` | 요청·수락·대화, 메시지 id는 앱이 만들어 재전송에 안전 |
| 접속 상태 | `presence`, `presence_marks` | 레이더. `UNLOGGED`(백업·WAL 제외), 좌표는 소수 셋째 자리(약 100m)로 반올림해 저장, 만료 행 1분마다 삭제. `presence_marks`는 최근 켜기·알림 시각만 기억(재시작 10초 제한·정원·알림 10분 간격) |
| 상품 | `products`, `product_barcodes`, `product_links`, `product_history`, `catalog_admins` | 바코드(GTIN-14) → 상품, 판매 링크, 수정 이력 |
| 검색 | `goods_searches` | 사진 기반 상품 검색 작업(Python 검색 서비스가 결과 기록) |
| 샘플 | `sample_photos` | 시연·예시용 더미 사진(출처·라이선스 기록) |
| 검색 카탈로그 | `catalog_malls`, `catalog_offers`, `catalog_offer_history`, `catalog_collect_jobs`, `catalog_raw_listings`, `catalog_query_cache`, `catalog_query_offers`, `catalog_images`, `catalog_embeddings` | Python 검색 서비스의 공개 판매처 목록·가격 이력·이미지·EmbeddingGemma 벡터(pgvector). 판매처 상품은 `product_id`로 `products`를 가리킬 수 있음(0004) |
| 이전 자료 | `prototype_diaries` | 첫 편집기 시절 다이어리(`GET /api/diaries`, 읽기 전용, 0004) |

**개인정보 변화:** 지금은 레이더 위치를 메모리에만 둡니다. 새 구조에서는 여러 프로세스가 공유하도록 `presence` 표에 둡니다. 그 대신 다음 조건을 지킵니다.
- 표는 `UNLOGGED`라 WAL과 백업에 남지 않고, 서버가 비정상 종료되면 사라집니다.
- 좌표는 소수 넷째 자리까지만 저장할 수 있고(`numeric(7,4)`), API는 Python과 같이 소수 셋째 자리로 반올림한 값만 넣습니다.
- 각 행에는 만료 시각(마지막 신호 + 90초, 선택한 공유 시간 중 이른 쪽)이 있고, API가 1분마다 만료된 행을 지웁니다.
- 로그아웃·탈퇴 때는 `stopPresence(userId)`가 그 회원의 `presence`·`presence_marks` 행을 바로 지웁니다(4단계에서 연결).

**운영 적용 조건:** 레이더 위치가 메모리가 아니라 DB 표(`presence`)에 저장되는 변화는 **`docs/PRIVACY.md`를 먼저 고친 뒤에** 운영에 적용합니다. 3단계 코드는 개발용 DB(`goodmorning_v2`)에서만 검증했고, 개인정보 안내는 아직 바꾸지 않았습니다.

## 6. API 계약

현재 Python API와 **같은 경로·형식**을 유지합니다. 오류는 항상 `{"detail": "한국어 안내"}`입니다(401·403은 앱이 공통 문구로 표시). 경로 목록과 세부 형식은 전환 작업 중 정리한 계약 문서를 따르며, 주요 그룹은 다음과 같습니다.

- 인증: `/auth/guest`, `/auth/me`, `/auth/{google|kakao|naver}/{start|complete}`, `/auth/register`, `/auth/profile`, `/auth/logout`, `/auth/delete`
- 다이어리: `/api/notebook/books`, `/api/notebook/pages[?book=]`, `/api/notebook/pages/{key}`, `/api/notebook/files`
  - 장 주소 `story:chiikawa`, `page:N`, `book:<32hex>:page:N`, 표지 `diary-cover`, `book:<id>:cover`, 금고 `home-note`는 그대로 받아 새 표로 변환합니다.
- 보물함: `/api/assets`, `/api/assets/{id}/trash`, `/api/trash`, `/api/trash/{id}/restore`, `/files/{id}/{file}`
- AI: `/api/stickers`(대기열 등록, 202), `/api/stickers/preview`, `/api/photos`, `/api/jobs`
- 교류: `/api/collectors/*`, `/api/nearby/*`
- 상품: `/api/goods/barcodes/{code}`, `/api/goods/searches`, `/api/goods/assets/{id}/product`

**토큰 호환:** 방문자 토큰 `guest.<발급시각>.<32hex>.<HMAC>`은 `data/access.key`로 서명을 확인합니다(Python과 같은 방식). 회원 토큰 `member.<43자>`는 SHA-256 해시로 `sessions`에서 찾습니다. 그래서 전환한 뒤에도 사용자는 다시 로그인하지 않아도 됩니다.

## 7. Python AI 워커 경계

```text
앱 ─POST /api/stickers─▶ Rust API ─INSERT ml_jobs + NOTIFY ml_jobs─▶ Python 워커
                         (사진은 data/assets/<id>/source.png)        (SAM → 깊이 → GLB)
앱 ◀─GET /api/jobs── Rust API ◀── UPDATE ml_jobs(progress, message) ──┘
                                  완료: INSERT stickers + sticker_ownership
```

- 워커는 `SELECT … FOR UPDATE SKIP LOCKED`로 작업을 하나씩 가져갑니다. 여러 대를 띄워도 같은 작업을 두 번 처리하지 않습니다.
- 진행률 문구(15% 분리, 35% 깊이, 50% 테두리, 80% 저장)는 지금과 같습니다.
- 서버를 다시 켜면 `running` 상태로 남은 작업을 실패로 바꾸고 다시 시도하도록 안내합니다.
- 미리보기(`/api/stickers/preview`)는 결과를 바로 돌려줘야 해서 큐를 쓰지 않습니다. 워커가 PC 안에서만 여는 HTTP(`127.0.0.1:8789/preview`, 동시 처리 1개)를 Rust가 호출합니다.
- 상태 확인(GPU, 모델 준비 여부)도 같은 내부 주소의 `/health`에서 받아 `/api/health`에 합칩니다.
- 워커 실행: `backend/`에서 `python -m server.ml_worker` (`GOODMORNING_V2_DATABASE_URL`, `GOODMORNING_DATA` 필요). Rust는 `GOODMORNING_ML_WORKER_URL`(기본 `http://127.0.0.1:8789`)로 워커를 찾습니다. 미리보기 요청은 정규화한 PNG 본문과 `X-Sticker-Box` 헤더(JSON 상자)로 보냅니다.
- 워커가 꺼져 있으면 `/api/health`는 200으로 `worker_ready:false`, `photo_ready:false`, `depth_ready:false`를 돌려주고, 미리보기는 503 안내를 돌려줍니다.
- 샘플 스티커 3개는 Rust가 시작할 때 `frontend/assets/samples`(`GOODMORNING_SAMPLE_IMAGES`)에서 `data/assets`로 복사하고 `engine='sample'`로 한 번만 넣습니다. 앱에는 기존과 같이 `engine:"sam3d-sample"`로 보입니다.
- 휴지통: 한국 날짜 D에 버린 항목은 D+8일 00:00(Asia/Seoul)에 소유 행을 지우고, 더는 아무도 갖지 않은 스티커는 행과 `data/assets/<id>` 폴더까지 지웁니다. Rust 서버가 시작할 때와 매일 자정에 실행합니다.

## 8. 전환 단계

| 단계 | 내용 | 상태 |
|---|---|---|
| 0 | 폴더 정리(frontend/backend/db), 불필요 파일 삭제, SQL 한 곳 | 완료 |
| 1 | 새 스키마, Rust 뼈대(설정·오류·인증 토큰 확인·상태·다이어리·금고), DB 통합 테스트, CI | 완료 |
| 2 | 보물함·휴지통·파일, AI 작업 큐와 Python 워커, 사진 업로드 | 완료 |
| 3 | 교류(공개·방명록·방문·친구·대화), 레이더(presence), 공통 요청 규칙(Origin 검사·보안 헤더·회원 요청 직렬화) | 완료 |
| 4 | 소셜 로그인·프로필·탈퇴, 상품·바코드·검색 연동, 상품 관리 화면 API | 완료 |
| 5 | 기존 DB → 새 DB 이전 도구(행 수 검증), 탈퇴 기록, 검색 서비스 v2 DB, Windows 운영 전환, Python API 삭제 | 완료 |

3단계 메모:
- 공통 규칙은 `controller/request_guard.rs`의 미들웨어 하나가 맡습니다: GET/HEAD/OPTIONS가 아닌 요청의 Origin 검사(허용 목록 또는 같은 호스트, 아니면 403), 회원별 요청 직렬화(`service/member_lock.rs`, `/api/nearby/watch` 제외), 모든 응답의 보안 헤더, `/api/nearby/`·`/api/admin/`·`/api/collectors/`의 `Cache-Control: no-store`(교류·레이더는 `Pragma: no-cache`도).
- 공개는 회원마다 한 다이어리의 한 장만 유지합니다. 장을 공개하면 그 다이어리의 `diary_shares`가 친구·레이더 공개(`to_friends`, `on_radar`)가 되고, 다른 다이어리의 공개는 내려갑니다(`on_browse`는 그대로). 스냅숏은 Python `snapshot()`과 같은 규칙으로 만들고 새 `revision`을 붙입니다.
- 방명록·방문은 다이어리 단위입니다. 방문 목록은 수집가별 최근 방문 한 줄로 보여 줍니다.
- 레이더 watch의 revision 키는 `data/access.key`에서 HMAC으로 유도해, API 프로세스가 여러 개여도 같은 값이 나옵니다.

4단계 메모:
- 소셜 로그인은 Python과 같은 흐름입니다. 설정은 `data/auth.local.json`(`GOOGLE_`·`KAKAO_`·`NAVER_LOGIN_` + `CLIENT_ID`·`CLIENT_SECRET`·`CALLBACK_URL`)이고 같은 이름의 환경변수가 우선합니다. `oauth_attempts`에는 해시만 저장하고(10분, 한 번만, 클라이언트별 30개), 가입 티켓(600초, 최대 2048개)과 탈퇴 때 연결 해제용 제공자 토큰(최대 600초)은 메모리에만 둡니다. 비밀값은 로그·응답에 나오지 않습니다.
- 방문자 승격(`keep_guest`)은 그 방문자 `users` 행을 회원으로 바꿔 자료를 그대로 두고, 옛 방문자 토큰은 `retired_visitors`(31일)로 막습니다.
- 탈퇴: 진행 중인 스티커 작업·상품 검색이 있으면 409. 즉시 접속 차단(`deleting`, 세션 삭제, 레이더 종료) 뒤 혼자 가진 스티커 폴더·작업 폴더·첨부 파일을 지우고 `users` 행을 지웁니다(나머지는 외래키 CASCADE). 지우지 못하면 202이고, 1분마다 도는 계정 정리 작업이 다시 시도합니다(만료된 시도·세션·차단 행, `data/backups`의 7일 지난 파일도 정리).
- 상품: 바코드 조회 순서는 내가 연결한 굿즈(`sticker_goods`) → 확인된 상품(`products`·`product_barcodes`) → 기본 목록(`barcode_products.json`, 시작할 때 읽음) → 검색 서비스(`/barcode`, UPCitemdb 답은 1일 동안 `goods_searches`에 기억). 사진 검색은 서버 전체 2개·회원당 1개(DB 고유 색인)이고 결과는 검색 서비스 `/search`가 300초 안에 줍니다.
- 상품 선택(직접 링크·바코드·검색 후보)은 스티커를 대기열에 넣을 때 확정해 `ml_jobs.input.goods`에 넣고, 워커가 완료하면서 `stickers.metadata.goods`와 `sticker_goods`를 씁니다. `/api/assets`의 `metadata.goods`는 **보는 사람의** `sticker_goods`에서 채웁니다(같은 스티커를 가진 다른 회원의 연결은 보이지 않음).
- 상품 관리자는 `catalog_admins` 표입니다. PC에서 `goodmorning-api grant-catalog-admin <회원 public_id>`로 추가합니다. Python의 등록 코드 승인(`/api/admin/catalog/enroll`, `/api/admin/catalog-enrollment/*`)은 옮기지 않았습니다.
- **관리 콘솔 결정:** 원격 읽기 전용 SQL 콘솔과 승인 흐름(`/api/admin/remote/*`, `/api/admin/approvals/*`, `/api/admin/summary`, `/api/admin/query`)은 옮기지 않고 410 `이 관리 기능은 서버 PC의 DB 도구를 사용해 주세요.`로 답합니다. DB 조회는 서버 PC의 DB 도구로 합니다.
- Python의 탈퇴 기록 파일(`data/privacy-erasure`)은 5단계에서 Rust로 옮겼습니다.

5단계 메모:
- **이전 도구** `goodmorning-api import-legacy [--from <기존 DB URL>] [--apply] [--catalog-admins <파일>]`(URL은 `GOODMORNING_LEGACY_DATABASE_URL`로도 받음). 한 트랜잭션에서 모든 표를 옮기고, 기본은 연습이라 끝에 되돌립니다. 빈 `goodmorning_v2`가 아니면(샘플 스티커 제외) 거부합니다. 기존 표마다 읽은 행 = 옮긴 행 + 건너뛴 행(이유별)을 출력하고, 새 표마다 쓴 행 수와 실제 행 수를 비교합니다. 하나라도 다르면 되돌리고 0이 아닌 종료 코드로 끝납니다. 출력은 행 수뿐이고, DB 오류도 오류 코드·표·제약 이름만 보여 줍니다(PostgreSQL 문구는 값을 인용할 수 있어 출력하지 않음).
- **옮기는 방식:** 소유자 문자열(`guest-<32hex>` 방문자, 프로필이 있으면 회원, `private` 관리자) → `users.legacy_owner`. 회원과 연결된 방문자는 기존 `app_users` id를 그대로 씁니다(탈퇴 기록이 id로 가리킴). 프로필·아바타·동의·탈퇴 상태, 소셜 연결, 살아 있는 세션(16진 SHA-256 → bytea, 만료 유지 → 다시 로그인하지 않음), 승격·탈퇴로 막힌 방문자, 스티커·소유·휴지통 시각, 굿즈 연결(`asset_product_links`, 없으면 확인된 `metadata.goods`), 장 주소(`story:chiikawa`·`page:N`→첫 다이어리, `book:<id>:…`→같은 id의 다이어리, 표지→다이어리 이름, `home-note`→금고), 첨부 파일(id 유지), 공개 장(`snapshot.page`→그 다이어리의 `diary_shares`, revision 유지), 친구·대화·다이어리별 방명록·방문(방문은 다이어리를 기록하지 않았으므로 공개 다이어리 또는 첫 다이어리), 상품·바코드(GTIN-14)·링크·수정 이력, 상품 관리자(`data/catalog-admins.local.json`), 검색 카탈로그 표 전체, 첫 편집기 다이어리. 상품 id는 `md5('goodmorning:product:' || 기존 id)`에서 만든 UUID라 모든 참조가 같은 상품을 가리킵니다.
- **옮기지 않는 것:** 진행 중이던 작업(`jobs`), 사진 검색 결과(`goods_searches`, 하루짜리 캐시), 로그인 시도(`oauth_attempts`, 10분), 레이더 위치(메모리), 기존 구조 투영 표(`user_notebooks`·`diary_pages`·`diary_page_items`, 원본은 `notebook_pages`), 샘플 스티커 행(Rust가 시작할 때 넣음). `data/assets`·`data/notebook-files` 파일은 경로가 같아 옮기지 않습니다.
- **탈퇴 기록:** 탈퇴를 시작하기 전에 `data/privacy-erasure/<user id>.json`(`user_id`, `owner_hash`, `at`, Python과 같은 형식)을 씁니다. 서버 시작 때와 1분마다 계정 정리에서 모든 기록을 다시 적용합니다: 그 방문자 소유자를 31일 동안 막고, 아직 남아 있는 회원은 `deleting`으로 바꾸고 세션을 지운 뒤 정리 작업이 다시 지웁니다. 31일 지난 기록은 지웁니다. 이전 도구도 기존 기록을 같은 트랜잭션에서 적용합니다.
- **검색 서비스:** 0004 마이그레이션이 검색 카탈로그 표(pgvector)를 v2 DB에 만들고, `backend/db/grants.sql`이 `goodmorning_search`에 상품 읽기와 공개 목록 표 쓰기만 줍니다. 검색 컨테이너는 `GOODMORNING_DATABASE_NAME=goodmorning_v2`로 접속합니다.
- **실행 권한:** `goodmorning-api migrate`는 DB 소유자(관리자 URL)로만 실행하고, 서버·이전·관리자 추가 명령은 마이그레이션이 모두 적용됐는지 확인한 뒤에만 동작합니다. 서버와 AI 워커는 `goodmorning_v2_api`(행 읽기·쓰기만, 구조 변경 불가)로 실행합니다. 새 서버에서 `data/access.key`가 없으면 Rust가 만듭니다.
- **호환 경로:** 앱이 빈 첫 장에서 한 번 읽는 `GET /api/diaries`를 Rust에 추가했습니다(`prototype_diaries`, 없으면 `[]`).
- **Windows 운영:** `GoodMorning-Server.cmd`의 켜기는 `backend/api/target/release/goodmorning-api.exe`(소스가 더 새로우면 `cargo build --release`)를 `127.0.0.1:8787`에서, AI 워커를 `python -m server.ml_worker`로, 검색 샌드박스를 함께 켭니다. 업데이트는 받기 → Rust 빌드 → pip → `goodmorning_v2` 백업(`pg_restore --list` 확인) → `migrate`·권한 → 검색 이미지 → 재시작입니다. 한 번만 쓰는 `backend/scripts/switch-to-rust.ps1`가 Python API 정지 → 기존 DB 백업 → 새 DB·역할 → `migrate` → 이전 연습 → 이전 적용 → 새 DB 백업 → 켜기를 합니다.

**실제 서버 PC에서 아직 확인하지 않은 것:**
- 운영 DB로 `switch-to-rust.ps1` 실행(이 PC에는 Docker·운영 DB가 없어 이전 도구는 테스트용 기존 스키마 DB로만 검증)
- 실제 구글·카카오·네이버 로그인과 연결 해제
- 실제 SAM 2.1·YOLO 모델로 AI 워커 스티커 생성
- 실제 검색 컨테이너(새 DB 접속·UPCitemdb·사진 검색)
- Flutter 앱을 Rust API에 연결한 전체 화면
- Linux용 Rust API 이미지 빌드(`backend/containers/api`, Docker 없음)
- 전환을 확인한 뒤 기존 DB `goodmorning`과 전환 백업을 지우는 일(남겨 두면 그 뒤 탈퇴한 회원의 자료가 v2 밖에 남음. Rust 계정 정리는 `data/backups`의 7일 지난 파일만 지움)
- 레이더 접속 상태를 DB에 두는 변화의 `docs/PRIVACY.md` 갱신(운영 적용 조건)

## 9. 테스트와 운영

- `backend/api`의 통합 테스트는 실제 PostgreSQL에서 돌립니다. 테스트마다 임시 DB를 만들고 지웁니다(`TEST_DATABASE_URL`).
- CI(GitHub Actions)는 pgvector PostgreSQL 서비스로 `cargo test`를 실행합니다.
- 운영: `GoodMorning-Server.cmd`의 켜기 메뉴가 Rust API와 AI 워커를 켜고, 업데이트 메뉴가 백업 확인 뒤 마이그레이션을 적용합니다.
