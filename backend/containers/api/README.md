# 공용 API 실행 (Linux Docker 호스트)

Windows 서버 PC는 기본적으로 Rust API를 직접 실행합니다. 애플리케이션 제어 정책이 자체 빌드한 exe를 차단하는 PC에서는 아래 Docker Desktop 모드를 사용합니다. 보안 정책을 끄거나 실행 차단을 해제하지 않습니다. 여기의 `compose.yml`은 별도 Linux 호스트용이며, Windows의 기존 DB를 연결하는 방식과 다릅니다.

## Windows: Docker API + 로컬 GPU 워커

`data/api-runtime.txt`에 `docker` 한 줄을 저장하면 `GoodMorning-Server.cmd`의 시작·중지·업데이트와 `switch-to-rust.ps1`이 API를 Docker로 실행합니다. 모드 파일은 Git에 올리지 않습니다. Docker Desktop이 켜져 있어야 하며 Rust/C++ 로컬 설치는 이 모드에서 필요하지 않습니다.

- API는 `goodmorning-api:local`, 기존 PostgreSQL은 `goodmorning-postgres`를 사용합니다. 새 DB 컨테이너를 만들지 않습니다.
- GPU 워커는 Windows Python/CUDA에서 실행하고 기존 `data/assets`·모델을 사용합니다. API는 `host.docker.internal`을 통해 DB·검색·워커에 접속합니다.
- Windows에 공개하는 API 포트는 `127.0.0.1:8787`뿐입니다. 기존 터널이 계속 이 포트를 사용합니다. DB와 GPU 워커를 LAN에 공개하지 않습니다.
- `docker_api.py build`는 소스 지문으로 이미지를 갱신합니다. 전용 Docker ignore는 공개 코드·샘플·약관만 빌드에 포함하고 `data/`, 로그인 설정, 키, 실제 사진은 제외합니다.
- 비밀번호는 로컬 키 파일에서 읽어 Docker 자식 프로세스 환경으로 전달합니다. 명령행·프론트·Git에 넣지 않습니다. Docker 관리자 권한을 가진 사람은 컨테이너 환경을 볼 수 있으므로 Docker 접근 권한은 서버 관리자에게만 부여합니다.
- API 컨테이너는 비루트 사용자, 읽기 전용 루트 파일시스템, 모든 Linux capability 제거, 권한 상승 금지로 실행합니다. 앱 데이터만 쓰기 가능한 bind mount로 연결합니다.
- 로그는 `docker logs goodmorning-api`, GPU 로그는 `logs/worker.err.log`에서 확인합니다. 로그를 공유할 때는 비밀값·개인정보를 먼저 확인합니다.

최초 전환은 기존 DB 백업 후 `switch-to-rust.ps1`을 사용합니다. 이미 이관한 DB에 `import-legacy --apply`를 반복하지 않습니다. 기존 DB와 백업은 보존합니다.

## Linux 별도 호스트

아래 Compose에는 GPU 워커가 포함되지 않습니다. 별도 워커 연결 없이는 스티커 작업이 대기합니다.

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
