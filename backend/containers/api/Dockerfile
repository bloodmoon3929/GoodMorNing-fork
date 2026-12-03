# GoodMorning Rust API (backend/api) for a Linux host. Build from the repository root:
#   docker build -f backend/containers/api/Dockerfile -t goodmorning-api:local .
# The Python AI worker (SAM 2.1/YOLO) is not part of this image; without it the
# API answers /api/health with worker_ready:false and sticker jobs wait.

FROM rust:1-bookworm AS build
WORKDIR /src/backend/api
COPY backend/api/Cargo.toml backend/api/Cargo.lock ./
# Cache dependencies in their own layer.
RUN mkdir src && echo 'fn main() {}' > src/main.rs && echo '' > src/lib.rs \
    && cargo build --release --locked && rm -rf src
COPY backend/api/src ./src
RUN touch src/main.rs src/lib.rs && cargo build --release --locked

FROM debian:bookworm-slim AS runtime
RUN apt-get update && apt-get install -y --no-install-recommends ca-certificates \
    && rm -rf /var/lib/apt/lists/* \
    && useradd --uid 10001 --home-dir /srv/goodmorning --shell /usr/sbin/nologin goodmorning \
    && mkdir -p /var/lib/goodmorning && chown 10001:10001 /var/lib/goodmorning
# The API reads these at run time, relative to its working directory.
WORKDIR /srv/goodmorning
COPY --from=build /src/backend/api/target/release/goodmorning-api /usr/local/bin/goodmorning-api
COPY backend/db/migrations backend/db/migrations
COPY backend/db/grants.sql backend/db/grants.sql
COPY backend/server/goods/barcode_products.json backend/server/goods/barcode_products.json
COPY frontend/assets/samples frontend/assets/samples
COPY docs/TERMS.md docs/PRIVACY.md docs/
ENV GOODMORNING_DATA=/var/lib/goodmorning \
    GOODMORNING_V2_LISTEN=0.0.0.0:8787
USER 10001:10001
EXPOSE 8787
CMD ["goodmorning-api"]
