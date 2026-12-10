# API 계약 (Flutter 앱 ↔ 백엔드)

Rust API(`backend/api`)가 지켜야 하는 요청·응답 형식입니다. 기준은 5단계에서 삭제한 Python API(2026-12-04)이고, 앱(`frontend/lib`)은 이 형식을 그대로 씁니다. 비밀값은 적지 않습니다.

## 공통

- **오류:** 항상 JSON `{"detail": "한국어 문구"}`. 앱은 401·403이면 공통 문구("접속이 만료됐어요…")를 보여 주고, 그 밖의 상태(≥400)는 `detail`을 그대로 보여 줍니다. 레이더(`nearby`)는 모든 상태의 `detail`을 보여 줍니다. 응답 본문은 항상 JSON이어야 합니다(앱이 무조건 `jsonDecode`).
- **토큰:** `Authorization: Bearer <token>`. 쿠키는 쓰지 않습니다.
  - 방문자: `guest.<발급 초 10자리>.<32hex>.<HMAC-SHA256 hex>`. 서명 문자열은 `guest:<발급>:<id>`, 키는 `data/access.key`(앞뒤 공백 제거)입니다. 발급 시각 기준 −60초 이상 30일 미만만 유효합니다. 소유자 문자열은 `guest-<id>`입니다. 회원으로 승격되었거나 탈퇴한 방문자는 거부합니다.
  - 회원: `member.<url-safe 43자>`. DB에는 SHA-256만 저장합니다. 만료는 7일이고, 24시간 동안 쓰지 않아도 끝납니다(`last_seen`은 5분마다 갱신).
- **프로필 미완료 회원:** `/api/*`와 `/files/*`에서 **428** `먼저 프로필 설정과 약관 확인을 마쳐 주세요.`를 돌려줍니다. 프로필 완료 조건은 `profile_ready`이면서 약관과 개인정보 버전이 모두 `2026-12-03-v4`인 것입니다.
- **토큰 없음 또는 잘못된 토큰:** 401 `접속 링크로 먼저 로그인해 주세요.`
- **Origin 검사(CSRF):** GET/HEAD/OPTIONS가 아닌 요청에 `Origin`이 있으면, 허용 목록(`GOODMORNING_FRONTEND_ORIGINS`, 기본 `https://niraaah.github.io`)에 있거나 같은 호스트여야 합니다. 아니면 403 `다른 사이트에서 보낸 요청은 허용되지 않습니다.`
- **CORS:** 허용 목록만 받습니다. 자격 증명은 보내지 않고, 메서드는 GET·POST·PUT·OPTIONS, 헤더는 Authorization·Content-Type, max-age는 600초입니다.
- **응답 헤더:** `Referrer-Policy: no-referrer`, `X-Content-Type-Options: nosniff`, `X-Frame-Options: SAMEORIGIN`. 그리고 `/api/nearby/`, `/api/admin/`, `/api/collectors/`에는 `Cache-Control: no-store`를 붙입니다.
- **회원 요청 직렬화:** 회원 요청은 소유자별로 하나씩 처리합니다(`/api/nearby/watch`만 예외).

## 인증 `/auth`

| 경로 | 요청 | 응답·오류 |
|---|---|---|
| `POST /auth/guest` | Origin이 허용 목록에 있어야 함 | `{token}`. 아니면 403 `앱에서 연결해 주세요.` |
| `GET /auth/me` | – | 회원: `{kind:"member", name, profile_ready(버전까지 확인), has_avatar, provider, profile_created(원래 profile_ready)}`. 그 밖: `{kind:"guest"}` |
| `GET /auth/providers` | 공개 | `{google\|kakao\|naver: {enabled, callback_url}}` |
| `GET /auth/legal` | 공개 | `{version, operator, contact, terms, privacy}`. 본문은 `docs/TERMS.md`, `docs/PRIVACY.md` |
| `POST /auth/{p}/start` | `{}` (선택: keep_guest, terms, privacy, age14, policy_version. 그 밖의 필드는 거부) | `{authorize_url, state, verifier}` (각각 token_urlsafe(32)). 저장은 해시만, 유효 10분. 설정 없음 503 `소셜 로그인 연결을 준비 중이에요…`. Origin이 콜백 주소의 출처와 다르면 400 `공개 웹 주소에서 소셜 로그인을 이용해 주세요.` 같은 클라이언트의 유효한 시도가 30개를 넘으면 429 `로그인 요청이 많아요. 10분 뒤 다시 시도해 주세요.` 인가 주소에는 `response_type=code, client_id, redirect_uri, state`를 넣고, Google은 `scope=openid`도 넣음. PKCE 없음 |
| `POST /auth/{p}/complete` | `{state, verifier, code}` | 시도를 한 번만 소비. 실패 400 `로그인 요청이 만료되었어요. 앱에서 다시 시작해 주세요.` 코드 교환 후 subject: Google `sub`, Kakao `id`, Naver `response.id`(resultcode `00`). 실패 502 `소셜 로그인을 확인하지 못했어요…` 기존 회원: `{token, guest_promoted}`. 새 회원: `{signup_token(43자), expires_in:600}`. 소셜의 이름·이메일·사진은 가져오지 않음 |
| `POST /auth/register` | `Profile` + `signup_token`, `keep_guest` (최대 2.9MB) | `{token, guest_promoted}`. 가입 만료 400 `가입 요청이 만료되었어요. 다시 로그인해 주세요.` 너무 큼 413 `사진은 2MB 이하로 선택해 주세요.` |
| `POST /auth/register/cancel` | `{signup_token}` | `{cancelled:true}` |
| `POST /auth/profile` | 회원. `{nickname, photo(base64), remove_photo, terms, privacy, age14, policy_version}` | `{saved:true}`. 닉네임은 NFKC 후 2~20자 글자·숫자·공백·`._-`. 아니면 422 `닉네임은 글자·숫자·공백·._-를 사용해 2~20자로 정해 주세요.` 동의가 필요할 때 422 `현재 약관·개인정보 안내와 만 14세 이상 여부를 확인해 주세요.` 사진은 2MB 이하 JPG·PNG·WebP 정지 사진만 받아 256×256 JPEG로 저장. 아니면 422 `2MB 이하의 JPG·PNG·WebP 정지 사진을 선택해 주세요.` |
| `GET /auth/avatar` | 회원 | `image/jpeg` 또는 404 |
| `POST /auth/logout` | – | 세션 폐기, 레이더 종료 → `{ok:true}` |
| `POST /auth/delete` | `{confirmation, acknowledged}` | 확인 문구는 프로필이 있으면 닉네임, 없으면 `회원탈퇴`. 틀리면 422 `삭제 안내를 확인하고 확인 문구를 정확히 입력해 주세요.` 진행 중인 작업이 있으면 409 `진행 중인 스티커·검색 작업이 끝난 뒤 탈퇴해 주세요.` 성공: 200 `{deleted:true, pending:false, provider_unlinked, message}` 또는 202 `{deleted:false, pending:true, …}` |

## 보물함·파일·AI

| 경로 | 요청 | 응답·오류 |
|---|---|---|
| `GET /api/health` | – | `{status:"ok", engine, gpu…, photo_ready, depth_ready}` (앱은 성공 여부만 봄) |
| `GET /api/assets?include_deleted=` | – | 최신순 `[asset]`. 내 것과 샘플 3개를 주고, 휴지통 항목은 `include_deleted`일 때만 포함. `asset = {id, name, kind:"sticker"\|"photo", engine, created(ISO), metadata, thumbnail:"/files/<id>/sticker.png", model:"/files/<id>/sticker.glb"\|null}` |
| `POST /api/stickers/preview` | multipart `photo`(PNG), `box`(JSON `[x0,y0,x1,y1]`, 0..1, 각 변 ≥0.02) | `{preview_png: base64}`. 처리 중이면 429 `다른 사진을 분리하고 있어요…`, 영역 오류 422 `굿즈를 감싸는 사각형을 선택해 주세요.` |
| `POST /api/stickers` → 202 | multipart `photo`(PNG), `name`(1~60), `engine`, `background`(`auto\|keep`), `box`, `goods_search_id`, `goods_candidate_id`, `goods_manual_url`, `goods_manual_title`, `goods_barcode` | `{id, state:"queued"}`. 이름 없음 422 `스티커 이름을 입력해 주세요.` 대기열이 가득 차면 429 `만드는 중인 스티커가 많아요…` |
| `POST /api/photos` → 201 | multipart `photo`(PNG/JPEG/WebP/GIF), `name` | `asset`(kind photo). GIF는 1600px·120프레임 이하 |
| `GET /api/jobs` | – | 최대 30개 `[{id, name, state, progress, message, asset_id, created}]` |
| `POST /api/assets/{id}/rename` | `{name}` | `{id, name}`. 앞뒤 공백을 지우고 1~60자가 아니면 422 `에셋 이름을 1~60자로 입력해 주세요.` 내 에셋이 아니면 404, 샘플은 403 `기본 샘플 에셋은 이름을 바꿀 수 없어요.` |
| `POST /api/assets/{id}/trash` | `{name}` | `{trashed:true, id}`. 이름이 다르면 422 `스티커 이름을 정확히 입력해야 삭제할 수 있어요.` 없으면 404 `에셋을 찾지 못했어요.` 샘플은 403 |
| `GET /api/trash` | – | `[asset + deleted_at]` |
| `POST /api/trash/{id}/restore` | – | `{restored:true, id}` |
| `GET /files/{id}/{file}` | 파일: `sticker.glb, sticker.png, sticker.json, sticker.ply, sticker.splat, process.jpg` | 소유자 또는 샘플만(휴지통 포함). 아니면 404. `photo.gif`가 있으면 sticker.png 요청에 GIF를 줌. `Cache-Control: private, no-store` |
| `PUT /api/goods/assets/{id}/product` | `{goods_search_id, goods_candidate_id, goods_manual_url, goods_manual_title, goods_barcode}` | `{metadata}`. 없으면 404 `수정할 수 있는 스티커를 찾지 못했어요.` |

**이미지 규칙:**
- 최대 16MB. 넘으면 413 `사진은 16MB 이하로 올려 주세요.`
- 2,400만 화소 이하
- EXIF 회전을 적용하고 RGBA로 바꾼 뒤 1600px 안으로 줄임
- 가로·세로 32px 이상
- 스티커는 움직이지 않는 PNG만 받음. 아니면 `스티커는 정지 PNG 사진만 올릴 수 있어요.`

**AI 진행 문구:**

| 진행률 | 문구 |
|---|---|
| 0 | `차례를 기다리고 있어요` |
| 15 | `사진에서 굿즈를 분리하고 있어요` |
| 35 | `굿즈의 깊이를 추정하고 있어요` |
| 50 | `흰 테두리와 볼록한 표면을 만들고 있어요` |
| 80 | `유광 스티커를 내 보물함에 저장하고 있어요` |
| 완료 | `내 보물함에 저장했어요!` |
| 실패 | 기본 `변환 중 오류가 발생했어요. 다른 사진으로 다시 시도해 주세요.` |
| 재시작 시 실패 처리 | `서버가 재시작되어 중단됐어요. 다시 시도해 주세요.` |

휴지통의 `POST /api/trash/{id}/purge {name}`는 휴지통에 있는 본인 보물을 이름 확인 후 영구 삭제합니다. 마지막 소유권이 사라진 경우 에셋과 파일을 함께 지웁니다.

## 다이어리 `/api/notebook`

| 경로 | 응답·오류 |
|---|---|
| `GET /books` | `[{id:"", title, design}, {id:<32hex>, title, design}…]`. design은 표지 디자인(forest·berry·navy·kraft·lavender, 기본 forest) |
| `POST /books {title}` → 201 | `{id, title, design}`. 이름 오류 422 `다이어리 이름을 24자 이내로 입력해 주세요.`, 25권이면 409 `다이어리는 25권까지 만들 수 있어요.` |
| `GET /pages?book=` | 장 주소 목록. 없는 권은 404 `다이어리를 찾지 못했어요.` |
| `POST /pages?book=` → 201 | `{key}` |
| `GET /pages/{key}` | 저장된 문서 또는 `null` |
| `PUT /pages/{key}` | `{saved:true}`. 512KiB 이하, items ≤60, diaryLayout ≤100. 표지는 title ≤24와 선택적 design(위 다섯 가지, 없으면 기존 값 유지, 그 밖은 422 `다이어리 표지 디자인을 확인해 주세요.`), 금고는 스타일과 폴라로이드 허용, 참조하는 파일·스티커는 내 것이어야 함 |
| `POST /files` → 201 | multipart `attachment`(16MB 이하). PNG로 정규화하거나 GLB를 확인한 뒤 `{__gmFile:<sha256(owner\0내용)>, name, type}` |
| `GET /files/{64hex}` | 내 파일만 |

장 주소는 `story:chiikawa`, `page:N`, `book:<id>:page:N`이고, 표지는 `diary-cover`, `book:<id>:cover`, 금고는 `home-note`입니다.

`GET /api/diaries`: 첫 편집기 시절 다이어리 문서 목록(최신순, 읽기 전용). 앱은 첫 장이 비었을 때 한 번 읽어 예전 배치를 옮깁니다. 이전한 자료가 없으면 `[]`입니다.

## 교류 `/api/collectors`, 레이더 `/api/nearby` (회원·프로필 완료 필요)

**`POST /api/nearby/start`**
- 요청: `{consent:true, radar:true, duration}`. `duration`은 0, 900, 1800, 3600, 7200, 10800, 18000, 36000, 86400 중 하나이고 0은 계속입니다.
- 응답: `{lease, duration_seconds|null, ttl_seconds:90}`
- 오류: 동의 없음 400 `위치 공유 동의가 필요해요.`, 다시 켜기 10초 제한 429 `잠시 후 다시 켜 주세요.`

**`POST /api/nearby/update`**
- 요청: `{lease, latitude, longitude, accuracy 0~250}`
- 응답: `{nearby, notify, remaining_seconds, clusters:[{band 0(≤300m)|1(≤600m)|2(≤1km), direction 0~7|null, count}], count}`
- 위치는 소수 셋째 자리로 반올림합니다. 앱에서 고른 임시 위치도 공유 동의를 받은 뒤 같은 경로로 보냅니다. ETRI 더미 미리보기는 이 API를 호출하지 않습니다.
- 오류: 20초 안에 다시 보내면 429 `위치는 30초마다 확인해 주세요.`, 임대(lease)가 무효면 409 `위치 공유가 끝났어요. 다시 켜 주세요.`

**`POST /api/nearby/watch`**
- 요청: `{lease, revision}`
- 최대 10초 동안 기다리다가 바뀌면 `{revision, clusters, nearby}`, 아니면 `{revision}`을 돌려줍니다.

**`POST /api/nearby/stop`**
- 요청: `{lease}`, 응답: `{stopped:true}`

**레이더 공통 규칙**
- 본문은 1KB 이하입니다.
- 위치 오류는 값을 되돌려주지 않고 422 `위치를 확인하지 못했어요. 위치 정확도와 권한을 확인해 주세요.`
- 회원이 아니면 403 `근처 알림은 소셜 로그인 후 켤 수 있어요.`
- 90초 동안 신호가 없으면 만료됩니다.
- 근처는 1km 이내입니다. 방향은 거리가 max(150, 두 정확도의 합성값+140) 이하이면 `null`입니다.

**교류 경로**

| 경로 | 응답·오류 |
|---|---|
| `GET /api/nearby/collectors` | 근처 수집가가 레이더에 보여 주는 다이어리마다 카드 하나, 최대 60개 `[{id:public_id, name, title?, reader_id:"share-<diary uuid>"}]` |
| `GET /api/collectors/sharing` | 내 다이어리마다 `[{book, title, visibility}]`. visibility는 `private`(비공개, 새 다이어리 기본) · `friends`(친구에게만) · `public`(전체 공개: 친구·레이더·훔쳐보기) |
| `POST /api/collectors/sharing {book, visibility}` | 다이어리 하나의 공개 범위를 바꾼 뒤 위 목록. 공개할 때 다이어리 전체를 그 시점 내용으로 공개하고, 다른 다이어리는 그대로 둡니다. 모르는 값은 422, 내 다이어리가 아니면 404 |
| `POST /api/collectors/sharing/refresh {book}` | 공개 중인 다이어리를 지금 내용으로 다시 공개 `{refreshed}`. 앱은 장을 게시할 때 부릅니다 |
| `GET/POST /api/collectors/publication {page}` | `{page}`. 장이 없으면 404 `편집 화면에서 장을 먼저 게시해 주세요.` 내용이 없으면 422 `공개할 사진이나 스티커가 있는 장을 선택해 주세요.` |
| `GET /api/collectors/browse` | 훔쳐보기 공개 목록 최대 100권. 각 항목은 `{id:public_id, reader_id, name, title, own}`. 내 공개 항목을 먼저 표시합니다. |
| `POST /api/collectors/browse {book}` | 선택한 다이어리의 모든 저장된 장을 순서대로 스냅숏으로 공개합니다. 첫 다이어리 식별자는 빈 문자열입니다. 기존 클라이언트의 `{page}`는 그 장만 공개합니다. |
| `POST /api/collectors/browse/{diary_id}/withdraw` | 소유자의 훔쳐보기 공개를 해제하고 공개 목록을 반환합니다. |
| `GET /api/collectors/diaries/{id}` | `{id, name, title?, self, friendship, state, revision, rows:[{kind, x, y, size, rotation, caption, goods_title, slot, image_path}]}`. 방문 기록을 남김. 기본 경로는 본인·친구·현재 1km 이내에 공개합니다. 훔쳐보기 목록의 `reader_id`를 사용하면 공개 중인 다이어리를 프로필 설정을 마친 회원이 위치 공유 없이 방문할 수 있습니다. 다이어리 전체 공유는 `pages`에 장별 용지 설정·항목을 제공합니다. 볼 권한이 없으면 404 `현재 볼 수 있는 공개 다이어리가 없어요.` |
| `GET /api/collectors/diaries/{id}/image/{slot}?revision=` | 이미지 바이트 |
| `GET/POST /api/collectors/diaries/{id}/guestbook {note≤300}` | `{entries:[{author_id, name, note, own, diary_title}], own_note}`. 내 다이어리에 쓰면 422 |
| `GET /api/collectors/guestbook` | 내 모든 다이어리의 방명록 |
| `GET /api/collectors/profiles/{id}` | 회원의 공개 식별자로 닉네임과 훔쳐보기 다이어리 목록 `{id, name, diaries:[{reader_id,title}]}`을 조회합니다. |
| `GET /api/collectors/visits` | `[{id, name, visited_at, available, reader_id?}]`. 방문한 다이어리가 훔쳐보기에 공개 중이면 `reader_id`를 포함합니다. |
| `POST /api/collectors/friends/{id}/request` | `{id, state}`. 닫힌 관계 409, 하루 20회 초과 429 |
| `GET /api/collectors/friends` | `[{id, name, title?, thread, state, published, diaries:[{reader_id:"share-<diary uuid>", title}]}]`. diaries는 수락한 친구가 친구에게 보여 주는 다이어리 |
| `POST /api/collectors/friends/{thread}/respond {accept}` | `{state}`. 없으면 404 `처리할 친구 요청을 찾을 수 없어요.` |
| `GET /api/collectors/messages/{thread}?before=` | `{has_more, messages:[{id, own, text, goods_title, sent_at}]}`. 50개씩 |
| `POST /api/collectors/messages/{thread}` | 요청 `{id(uuid), text 1~1000, goods_slot?, publication?}` → `{sent:true}`. 공개 내용이 바뀌었으면 409, 분당 15개 초과 429 |

대화 경로는 기존 클라이언트 호환용입니다. 현재 앱의 다이어리 교류는 방명록 경로를 사용합니다.

## 상품

**`GET /api/goods/barcodes/{code}`**
- 바코드는 8자리 또는 12~14자리이고 GTIN 확인 숫자가 맞아야 합니다.
- 조회 순서: 내가 연결한 굿즈 → 확인된 상품 → 기본 목록 → 외부 조회(UPCitemdb, Python 검색 서비스 `127.0.0.1:8788/barcode`)
- 응답: `{barcode, item, lookup_source}`, 또는 `{barcode, item:null, external_lookup:"not_found"|"rate_limited"|"unavailable"}`

**`POST /api/goods/searches`** → 202
- multipart `photo`, `query`, `box`
- 응답 `{id, state:"running"}`. 결과는 검색 서비스(`/search`)가 채웁니다.

**`GET /api/goods/searches/{id}`**
- `{id, state, items, sources, guidance}`

**상품 연결 규칙**
- 직접 링크는 허용된 쇼핑몰 주소만 받습니다.
- 바코드 하나만 주거나, 검색 결과에서 후보 하나를 고를 수 있습니다. 검색 결과는 1일 안에서만 쓸 수 있습니다.

**관리 화면(`/admin/`, `/db/`)**
- `/api/presentation/catalog`(공개): 확인된 상품 목록
- 상품 관리 `/api/admin/catalog/{access,list,save,retire}`: 상품 관리자 회원만 쓸 수 있습니다.

**Rust API에서 의도적으로 달라진 점 (4단계)**
- [변경] 상품 관리의 `version`은 날짜·시각이 아니라 정수(저장할 때마다 1 증가)입니다. 화면은 받은 값을 그대로 돌려보내므로 바꿀 것이 없습니다. `variant_id`는 상품 id(UUID)이고, 한 상품에 바코드 하나를 저장합니다.
- [변경] 상품 관리자 등록은 PC의 CLI `goodmorning-api grant-catalog-admin <public_id>`로 합니다. `/api/admin/catalog/enroll`, `/api/admin/catalog-enrollment/*`는 410입니다.
- [변경] 원격 SQL 콘솔·승인(`/api/admin/remote/*`, `/api/admin/approvals/*`, `/api/admin/summary`, `/api/admin/query`)은 410 `이 관리 기능은 서버 PC의 DB 도구를 사용해 주세요.`입니다.
- [변경] 탈퇴 409는 그 회원의 대기·진행 중 스티커 작업과 진행 중 검색만 봅니다(Python은 서버 전체 작업을 봤음).
- [변경] `GET /auth/avatar`의 404 본문은 `{"detail": "프로필 사진이 없어요."}`입니다. 검색 id·`confirmation_search_id`는 32자 hex(UUID)입니다.
- [변경] `/api/assets`의 `metadata.goods`는 요청한 사람이 연결한 굿즈입니다(스티커를 공유한 다른 소유자의 연결은 보이지 않음).

## 자유 사용 측정 (`/api/study/sessions`)

- `PUT` (로그인한 방문자·회원): 측정을 종료한 세션 하나를 저장합니다. 동의(`server_consent`)·형식을 확인하고 같은 세션의 같은 내용 재전송은 한 건으로 둡니다. 내용이 다르면 409입니다.
- 기록 형식(`schema_version` 1): 이벤트마다 `seq`, `ts`, `t_session_ms`, `screen`, `event`, 선택 `page`(다이어리 장 번호), `target`, `data`. 이벤트 종류는 `session_start`, `session_resumed`, `session_end`, `screen_view`, `action`, `pointer`, `scroll`, `page_view`, `api`, `result`, `error`입니다.
  - `pointer.data.element`: 누른 곳의 `role`(`button`, `text_field`, `link`, `slider`, `toggle`, `image`, `tappable`)과 선택 `label`(앱 고정 문구, 80자 이하).
  - `page_view.data`: `page`, `pages`, `editing`.
  - `api.data`: `method`, `route`(소문자 경로, 식별자는 `:id`, 120자 이하), `status`(0은 네트워크 실패), `duration_ms`, `result`(`success`/`failure`), 선택 `reason`.
  - `result`: `target`이 작업(`sticker_upload`, `sticker_job`, `goods_search`), `data.result`와 선택 `reason`.
  - `error.data.error_type`: 오류 종류 이름만.
  - 형식에 맞지 않는 값은 422입니다.
- `GET`: 제공하지 않으며 405로 거절합니다. 인증된 방문자·회원도 전체 평가 기록을 조회할 수 없습니다. 운영자는 서버 PC의 `GoodMorning-Server.cmd export-studies`로 로컬 JSONL 파일을 내보내고 `analysis/analyze.py --input <파일>`로 분석합니다.
