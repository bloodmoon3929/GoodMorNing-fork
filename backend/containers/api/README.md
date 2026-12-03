# 공용 API 실행

GitHub Pages에는 Flutter를 배포하고 API는 상시 실행되는 Linux Docker 호스트에서 운영합니다. 여기의 Compose는 API와 pgvector PostgreSQL을 띄웁니다. PostgreSQL 포트는 Docker 내부에 두고, API의 loopback 포트 앞에 HTTPS 리버스 프록시를 연결합니다. 근처 수집가 상태는 프로세스 메모리에 있으므로 API 프로세스는 한 개로 실행합니다.

## 새 DB로 시작

1. 저장소 루트에서 `python3 backend/scripts/build_api_image.py`를 실행합니다. 배포할 다른 호스트에서 이미지를 받는다면 `GOODMORNING_API_IMAGE`에 레지스트리의 이미지 이름을 지정합니다.
2. 실행 호스트의 비밀값 관리에서 `POSTGRES_PASSWORD`를 지정하고 `docker compose -f backend/containers/api/compose.yml up -d db`를 실행합니다.
3. 같은 DB 비밀번호를 포함하는 관리자 DSN을 `GOODMORNING_ADMIN_DATABASE_URL` 환경 변수에 임시로 준비합니다. 주소는 Compose의 `db:5432`이고 DB와 관리 사용자 이름은 `goodmorning`입니다. `docker compose -f backend/containers/api/compose.yml run --rm -e GOODMORNING_ADMIN_DATABASE_URL api python -m server.bootstrap`을 실행합니다. 이 명령은 빈 DB에만 적용되며 런타임 API·검색·상품 관리 역할을 준비합니다.
4. `docker compose -f backend/containers/api/compose.yml run --rm api python backend/scripts/setup_models.py`로 모델을 준비합니다. 소셜 로그인 설정은 앱 볼륨의 `auth.local.json`으로 전달하고, 상품 관리자 권한은 기존 승인 절차로 부여합니다.
5. `docker compose -f backend/containers/api/compose.yml up -d api`로 시작합니다. 공개 HTTPS API 원점을 원본 GitHub 저장소의 `APP_API_URL`에 설정하고 Pages를 배포합니다. 다른 Pages 원점을 쓰는 경우 API의 `GOODMORNING_FRONTEND_ORIGINS`도 함께 지정합니다.

`postgres` 볼륨에는 DB가, `application` 볼륨에는 사진·스티커·모델과 런타임 설정이 저장됩니다. 기존 데이터를 옮길 때는 DB와 앱 파일을 같은 시점에 백업하고 별도 대상에서 복원과 권한을 검증합니다. 실제 도입 전 HTTPS 원점에서 가입·로그인, 상품 관리자 등록, 바코드 조회와 스티커 연결, 재접속 후 저장 확인을 실행합니다.
