# 공용 API 실행 (Linux Docker 호스트)

Windows 서버 PC는 이 이미지를 쓰지 않고 `GoodMorning-Server.cmd`로 같은 Rust API를 직접 실행합니다. 여기의 Compose는 다른 Linux 호스트에서 Rust API와 pgvector PostgreSQL을 띄우는 구성입니다. AI 워커(SAM 2.1·YOLO, Python)는 포함하지 않으므로 이 구성만으로는 스티커 만들기가 대기 상태로 남습니다.

이 저장소의 작업 PC에는 Docker가 없어 이 이미지는 빌드·실행해 보지 않았습니다.

## 새 DB로 시작

```bash
export POSTGRES_PASSWORD=...            # 관리자 비밀번호 (호스트 비밀값 관리에서)
docker compose -f backend/containers/api/compose.yml build api
docker compose -f backend/containers/api/compose.yml up -d db
docker compose -f backend/containers/api/compose.yml exec db psql -U goodmorning -d goodmorning_v2 \
  -c "CREATE ROLE goodmorning_v2_api LOGIN PASSWORD '<API 비밀번호>'"
GOODMORNING_V2_DATABASE_URL="postgres://goodmorning:$POSTGRES_PASSWORD@db:5432/goodmorning_v2" \
  docker compose -f backend/containers/api/compose.yml run --rm api goodmorning-api migrate
docker compose -f backend/containers/api/compose.yml exec -T db psql -U goodmorning -d goodmorning_v2 < backend/db/grants.sql
export GOODMORNING_V2_DATABASE_URL="postgres://goodmorning_v2_api:<API 비밀번호>@db:5432/goodmorning_v2"
docker compose -f backend/containers/api/compose.yml up -d api
```

`postgres` 볼륨에는 DB가, `application` 볼륨에는 사진·스티커·`access.key`·`auth.local.json`이 저장됩니다. 기존 데이터를 옮길 때는 서버 PC의 `goodmorning_v2` 백업(`data/backups/goodmorning_v2-*.dump`)과 `data/` 폴더를 같은 시점에 옮기고 복원을 검증합니다.
