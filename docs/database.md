# 현재 서비스 DB 명세

기준: 2026-12-04 (Rust API 전환, v2 DB). 정확한 열·제약은 `backend/db/migrations/0001~0004`가 실행 명세이고, 실행 권한은 `backend/db/grants.sql`입니다. 모든 시간은 TIMESTAMPTZ(UTC), 자유 형식 문서는 JSONB, 가격은 KRW 정수입니다.

## 저장 위치와 권한

- DB는 서버 PC의 Docker 컨테이너 `goodmorning-postgres`(PostgreSQL 17 + pgvector 0.8.7, `127.0.0.1:55432`)의 데이터베이스 `goodmorning_v2`입니다. 자료는 Docker 볼륨 `goodmorning-pgdata`에 있습니다.
- 역할: 관리자 `goodmorning`(`data/postgres.key`, `goodmorning-api migrate`·백업·이전만), `goodmorning_v2_api`(Rust API와 Python AI 워커, 행 읽기·쓰기만, 구조 변경 불가), `goodmorning_search`(격리 검색 컨테이너, 상품 읽기와 공개 판매처 표 쓰기만, 계정·다이어리 표 접근 불가). 비밀번호는 `data/postgres-*.key`에 있고 Git에 올리지 않습니다.
- 파일은 DB 밖 `data/`에 있습니다: 스티커·사진 `data/assets/<id>/`, 다이어리 첨부 `data/notebook-files/<id>`, 판매처 상품 썸네일 `data/catalog-images/`. DB에는 참조와 메타데이터만 둡니다.
- 탈퇴 기록 `data/privacy-erasure/<user id>.json`은 DB 백업과 따로 두어, 오래된 백업을 복원해도 탈퇴 회원이 되살아나지 않게 합니다(31일).
- 예전 Python API의 DB(`goodmorning`)는 전환 스크립트가 지우지 않지만 서버는 더 이상 쓰지 않습니다. 전환을 확인한 뒤 지웁니다(그 뒤 탈퇴한 회원의 자료가 남지 않게).

## 표

| 영역 | 표 | 역할·주요 항목 |
| --- | --- | --- |
| 사용자 | `users` | 방문자·회원·관리자(`kind`). `legacy_owner`(Python 소유자 문자열 `guest-…`/`member-…`/`private`, 방문자 토큰 호환), 공개 id, 표시 이름, 동의 버전, 아바타(256×256 JPEG), 탈퇴 상태 |
| | `auth_identities` | 구글·카카오·네이버 provider·subject → 회원. 비밀번호·제공자 토큰은 저장하지 않음 |
| | `sessions` | 회원 토큰의 SHA-256만. 7일 만료·24시간 미사용 만료·폐기 |
| | `retired_visitors` | 승격·탈퇴로 막은 방문자 소유자의 해시(31일) |
| | `oauth_attempts` | 소셜 로그인 시도의 해시값(10분, 한 번만) |
| 스티커 | `stickers` | 스티커·폴라로이드 사진 한 번만 저장(이름·엔진·메타데이터) |
| | `sticker_ownership` | 누가 가졌는지(만듦·선물·공유·샘플)와 휴지통 시각(`trashed_at`, 7일 뒤 자정 정리) |
| | `sticker_goods` | 소유자별로 확인한 굿즈 스냅숏, 선택적 상품·GTIN |
| AI 작업 | `ml_jobs` | Rust가 넣고 Python AI 워커가 처리하는 스티커 작업(진행률·문구) |
| 다이어리 | `diaries` | 권별 다이어리(첫 다이어리 하나, 최대 25권), 이름·순서 |
| | `diary_pages` | 장 본문(JSONB: `items` 스티커 ≤60, `diaryLayout` 폴라로이드 ≤100) |
| | `safes` | 홈 금고 문 이름·색·크기와 붙인 스티커·폴라로이드 |
| | `page_files` | 다이어리 첨부(PNG·GLB) id(소유자+내용의 SHA-256)와 소유자 |
| | `prototype_diaries` | 첫 편집기 시절 다이어리(이전 자료, `GET /api/diaries`, 읽기 전용) |
| 교류 | `diary_shares` | 다이어리별 공개 범위(친구·레이더·훔쳐보기)와 공개 장 스냅숏·revision |
| | `guestbook`, `diary_visits` | 다이어리별 방명록과 방문 |
| | `friendships`, `messages` | 친구 요청·수락·대화(앱이 만든 메시지 id로 재전송 안전) |
| 레이더 | `presence`, `presence_marks` | UNLOGGED(WAL·백업 제외), 좌표 반올림, 만료 행 1분마다 삭제 |
| 상품 | `products`, `product_barcodes`, `product_links`, `product_history`, `catalog_admins` | 확인된 상품, GTIN-14 바코드, 판매 링크, 수정 이력, 상품 관리자 |
| | `goods_searches` | 사진 기반 상품 검색 상태(회원당 진행 1개, 하루 뒤 정리) |
| | `sample_photos` | 시연용 예시 사진(출처·라이선스) |
| 검색 카탈로그 | `catalog_malls`, `catalog_offers`, `catalog_offer_history`, `catalog_collect_jobs`, `catalog_raw_listings`, `catalog_query_cache`, `catalog_query_offers`, `catalog_images`, `catalog_embeddings` | Python 검색 서비스가 쓰는 공개 판매처 목록·가격 이력·수집 기록·15분 검색 캐시·썸네일·EmbeddingGemma 벡터(pgvector, 차원은 `vector_dims` 제약). 판매처 상품은 `product_id`로 `products`를 가리킬 수 있음. 사용자 사진과 검색 벡터는 저장하지 않음 |

## 상품과 내 스티커를 연결하는 규칙

1. 판매처에서 모은 정보는 `catalog_offers` 후보로 저장합니다. AI 유사도만으로 상품을 합치거나 확인하지 않습니다.
2. 확인된 상품(`products`)은 상품 관리자만 만들고 고칩니다. 수정은 버전으로 충돌을 막고 `product_history`에 남깁니다.
3. 사용자가 고른 굿즈는 스티커를 대기열에 넣을 때 확정하고, AI 워커가 완료하면서 `sticker_goods`에 그 사람의 연결로 저장합니다. 한 사람의 선택이 공용 상품 확인을 뜻하지 않습니다.

## 바뀐 이력

- 2026-11-27: SQLite → PostgreSQL(Python API).
- 2026-12-04: 새 구조(v2) 설계와 Rust API 1~4단계.
- 2026-12-04 5단계: `goodmorning-api import-legacy`로 기존 DB를 `goodmorning_v2`로 옮기고(행 수 검증, 기본 연습·`--apply`만 저장), 검색 카탈로그를 v2로 옮김(0004). Python API와 기존 스키마 파일(`backend/db/legacy`)은 삭제했습니다. 옮기는 규칙은 [Rust 전환 설계서](backend-rust-design.md) 8장에 있습니다.

상품 수집·사진 검색 품질과 실제 판매처 접속 결과는 DB 구조와 별개로 확인해야 합니다.
