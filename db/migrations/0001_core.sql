-- GoodMorning v2 schema (Rust API). Applied in file-name order by
-- `goodmorning-api migrate`. All times are UTC (timestamptz); free-form
-- page layouts are JSONB, everything relational is a real column.
-- Requires PostgreSQL 13+ (gen_random_uuid is built in).

-- ---------------------------------------------------------------- users
CREATE TABLE users (
    id              uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    kind            text NOT NULL CHECK (kind IN ('visitor', 'member', 'local')),
    -- The owner string the Python API used ('guest-<32hex>', 'member-<32hex>',
    -- 'private'). Signed visitor tokens keep naming it, so it stays unique.
    legacy_owner    text UNIQUE,
    display_name    text CHECK (display_name IS NULL OR length(display_name) BETWEEN 1 AND 24),
    public_id       uuid NOT NULL UNIQUE DEFAULT gen_random_uuid(),  -- shown to other collectors
    profile_ready   boolean NOT NULL DEFAULT false,
    terms_version   text,
    privacy_version text,
    avatar          bytea,                 -- 256x256 JPEG, members only
    agreed_at       timestamptz,
    deleting        boolean NOT NULL DEFAULT false,
    deletion_requested_at timestamptz,
    created_at      timestamptz NOT NULL DEFAULT now(),
    last_seen_at    timestamptz NOT NULL DEFAULT now()
);

CREATE TABLE auth_identities (
    provider   text NOT NULL CHECK (provider IN ('google', 'kakao', 'naver')),
    subject    text NOT NULL CHECK (length(subject) BETWEEN 1 AND 255),
    user_id    uuid NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    created_at timestamptz NOT NULL DEFAULT now(),
    PRIMARY KEY (provider, subject)
);
CREATE INDEX auth_identities_user ON auth_identities(user_id);

-- Only a SHA-256 of each bearer token is stored.
CREATE TABLE sessions (
    token_hash  bytea PRIMARY KEY CHECK (length(token_hash) = 32),
    user_id     uuid NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    created_at  timestamptz NOT NULL DEFAULT now(),
    expires_at  timestamptz NOT NULL,           -- 7 days after login
    last_seen   timestamptz NOT NULL DEFAULT now(),  -- idle for 24 h ends the session
    revoked_at  timestamptz
);
CREATE INDEX sessions_user ON sessions(user_id);

-- Visitor tokens are signed, not stored; a visitor promoted to a member
-- or deleted is blocked here (only a hash of the owner string is kept).
CREATE TABLE retired_visitors (
    owner_hash bytea PRIMARY KEY CHECK (length(owner_hash) = 32),
    expires_at timestamptz NOT NULL
);

-- One social-login attempt: state and verifier are two random secrets the
-- browser keeps; only their hashes are stored. Consumed exactly once.
CREATE TABLE oauth_attempts (
    state_hash     bytea PRIMARY KEY CHECK (length(state_hash) = 32),
    verifier_hash  bytea NOT NULL CHECK (length(verifier_hash) = 32),
    provider       text NOT NULL CHECK (provider IN ('google', 'kakao', 'naver')),
    client_hash    bytea NOT NULL,              -- rate limit key (HMAC of client IP)
    config_hash    bytea NOT NULL,              -- provider settings at start time
    origin         text NOT NULL,
    visitor_id     uuid REFERENCES users(id) ON DELETE CASCADE,  -- visitor to promote
    policy_version text,
    created_at     timestamptz NOT NULL DEFAULT now(),
    expires_at     timestamptz NOT NULL,        -- 10 minutes
    consumed_at    timestamptz
);
CREATE INDEX oauth_attempts_client ON oauth_attempts(client_hash, expires_at);

-- ------------------------------------------------------ products/barcodes
CREATE TABLE products (
    id          uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    title       text NOT NULL CHECK (length(title) BETWEEN 1 AND 300),
    brand       text CHECK (brand IS NULL OR length(brand) <= 120),
    description text CHECK (description IS NULL OR length(description) <= 2000),
    image_url   text,
    status      text NOT NULL DEFAULT 'unverified'
                CHECK (status IN ('unverified', 'verified', 'retired')),
    source      text NOT NULL DEFAULT 'manual',          -- manual | seed | upcitemdb | ...
    version     integer NOT NULL DEFAULT 1,              -- optimistic locking for edits
    created_at  timestamptz NOT NULL DEFAULT now(),
    updated_at  timestamptz NOT NULL DEFAULT now()
);

-- GTIN-14 normalised (EAN-13/UPC-A/EAN-8 are left-padded).
CREATE TABLE product_barcodes (
    gtin       char(14) PRIMARY KEY CHECK (gtin ~ '^[0-9]{14}$'),
    product_id uuid NOT NULL REFERENCES products(id) ON DELETE CASCADE
);
CREATE INDEX product_barcodes_product ON product_barcodes(product_id);

CREATE TABLE product_links (
    id         uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    product_id uuid NOT NULL REFERENCES products(id) ON DELETE CASCADE,
    url        text NOT NULL CHECK (url ~ '^https?://'),
    label      text,
    affiliate  boolean NOT NULL DEFAULT false,
    UNIQUE (product_id, url)
);

CREATE TABLE product_history (
    id         bigserial PRIMARY KEY,
    product_id uuid NOT NULL REFERENCES products(id) ON DELETE CASCADE,
    editor_id  uuid REFERENCES users(id) ON DELETE SET NULL,
    action     text NOT NULL CHECK (action IN ('create', 'update', 'retire', 'restore')),
    snapshot   jsonb NOT NULL,
    created_at timestamptz NOT NULL DEFAULT now()
);

CREATE TABLE catalog_admins (
    user_id    uuid PRIMARY KEY REFERENCES users(id) ON DELETE CASCADE,
    granted_at timestamptz NOT NULL DEFAULT now()
);

-- Demo / example photos shipped with the app (no user data).
CREATE TABLE sample_photos (
    id         text PRIMARY KEY CHECK (id ~ '^[a-z0-9-]{1,40}$'),
    title      text NOT NULL,
    asset_path text NOT NULL,          -- e.g. assets/samples/photozone.jpg
    source     text NOT NULL,          -- where it came from
    license    text NOT NULL,
    product_id uuid REFERENCES products(id) ON DELETE SET NULL
);

-- -------------------------------------------------------------- stickers
-- A sticker (or polaroid photo) exists once; people own it through
-- sticker_ownership, so the same sticker can be shared or gifted.
CREATE TABLE stickers (
    id          text PRIMARY KEY CHECK (id ~ '^[A-Za-z0-9_-]{1,80}$'),
    kind        text NOT NULL CHECK (kind IN ('sticker', 'photo')),
    name        text NOT NULL CHECK (length(name) BETWEEN 1 AND 60),
    engine      text NOT NULL,                       -- sam2-gaussian | photo | sample
    creator_id  uuid REFERENCES users(id) ON DELETE SET NULL,
    metadata    jsonb NOT NULL DEFAULT '{}',     -- pipeline info from the ML worker
    created_at  timestamptz NOT NULL DEFAULT now()
);

CREATE TABLE sticker_ownership (
    sticker_id  text NOT NULL REFERENCES stickers(id) ON DELETE CASCADE,
    user_id     uuid NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    origin      text NOT NULL DEFAULT 'created' CHECK (origin IN ('created', 'gift', 'shared', 'sample')),
    acquired_at timestamptz NOT NULL DEFAULT now(),
    trashed_at  timestamptz,               -- in the bin; purged 7 days later at 00:00
    PRIMARY KEY (sticker_id, user_id)
);
CREATE INDEX sticker_ownership_user ON sticker_ownership(user_id, acquired_at DESC);

-- The goods each owner linked to a sticker (a snapshot, so it survives
-- product edits), optionally pointing at a catalog product.
CREATE TABLE sticker_goods (
    sticker_id   text NOT NULL REFERENCES stickers(id) ON DELETE CASCADE,
    user_id      uuid NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    product_id   uuid REFERENCES products(id) ON DELETE SET NULL,
    gtin         char(14),
    match_method text NOT NULL CHECK (match_method IN ('manual', 'user_selected_recommendation', 'barcode')),
    snapshot     jsonb NOT NULL,                 -- title, url, source, affiliate, price, image
    confirmed_at timestamptz NOT NULL DEFAULT now(),
    PRIMARY KEY (sticker_id, user_id)
);
CREATE INDEX sticker_goods_gtin ON sticker_goods(user_id, gtin) WHERE gtin IS NOT NULL;

-- Photo-based goods searches run by the Python search service.
CREATE TABLE goods_searches (
    id         uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    user_id    uuid NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    state      text NOT NULL CHECK (state IN ('running', 'completed', 'failed')),
    body       jsonb NOT NULL DEFAULT '{}',
    created_at timestamptz NOT NULL DEFAULT now()
);
CREATE INDEX goods_searches_user ON goods_searches(user_id, created_at DESC);

-- Work handed to the Python ML worker (SAM 2.1, YOLO depth, GLB).
CREATE TABLE ml_jobs (
    id          uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    user_id     uuid NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    kind        text NOT NULL CHECK (kind IN ('sticker')),
    state       text NOT NULL DEFAULT 'queued'
                CHECK (state IN ('queued', 'running', 'completed', 'failed')),
    progress    smallint NOT NULL DEFAULT 0 CHECK (progress BETWEEN 0 AND 100),
    message     text NOT NULL DEFAULT '',
    input       jsonb NOT NULL,            -- upload path, name, crop box, goods fields
    sticker_id  text REFERENCES stickers(id) ON DELETE SET NULL,
    worker      text,                      -- claiming worker id
    created_at  timestamptz NOT NULL DEFAULT now(),
    started_at  timestamptz,
    finished_at timestamptz
);
CREATE INDEX ml_jobs_queue ON ml_jobs(created_at) WHERE state = 'queued';
CREATE INDEX ml_jobs_user ON ml_jobs(user_id, created_at DESC);

-- --------------------------------------------------------------- diaries
CREATE TABLE diaries (
    id         uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    owner_id   uuid NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    is_first   boolean NOT NULL DEFAULT false,     -- the diary every user starts with
    title      text NOT NULL DEFAULT '나의 수집 다이어리' CHECK (length(title) BETWEEN 1 AND 24),
    position   integer NOT NULL DEFAULT 0,
    created_at timestamptz NOT NULL DEFAULT now(),
    updated_at timestamptz NOT NULL DEFAULT now()
);
CREATE UNIQUE INDEX diaries_one_first ON diaries(owner_id) WHERE is_first;
CREATE INDEX diaries_owner ON diaries(owner_id, position);

-- body keeps the client's page document: items (stickers), diaryLayout
-- (polaroids), paperStyle. Limits match the current API.
CREATE TABLE diary_pages (
    diary_id   uuid NOT NULL REFERENCES diaries(id) ON DELETE CASCADE,
    page_no    integer NOT NULL CHECK (page_no BETWEEN 1 AND 9999),
    body       jsonb NOT NULL DEFAULT '{"items": [], "diaryLayout": []}',
    updated_at timestamptz NOT NULL DEFAULT now(),
    PRIMARY KEY (diary_id, page_no),
    CHECK (jsonb_typeof(body -> 'items') = 'array' AND jsonb_array_length(body -> 'items') <= 60),
    CHECK (jsonb_typeof(body -> 'diaryLayout') = 'array' AND jsonb_array_length(body -> 'diaryLayout') <= 100)
);

-- The safe on the home screen: door style plus its decorations.
CREATE TABLE safes (
    owner_id   uuid PRIMARY KEY REFERENCES users(id) ON DELETE CASCADE,
    name       text NOT NULL DEFAULT '' CHECK (length(name) <= 24),
    color      text NOT NULL DEFAULT 'mint' CHECK (color IN ('mint', 'rose', 'sky', 'cream')),
    size       text NOT NULL DEFAULT 'large' CHECK (size IN ('compact', 'large', 'wide')),
    body       jsonb NOT NULL DEFAULT '{"items": [], "diaryLayout": []}',
    updated_at timestamptz NOT NULL DEFAULT now()
);

-- Photos attached to pages (PNG, content-addressed per owner).
CREATE TABLE page_files (
    id         char(64) PRIMARY KEY CHECK (id ~ '^[0-9a-f]{64}$'),
    owner_id   uuid NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    mime       text NOT NULL CHECK (mime IN ('image/png', 'model/gltf-binary')),
    created_at timestamptz NOT NULL DEFAULT now()
);

-- Who may see a diary. Each flag is an independent audience.
CREATE TABLE diary_shares (
    diary_id    uuid PRIMARY KEY REFERENCES diaries(id) ON DELETE CASCADE,
    to_friends  boolean NOT NULL DEFAULT false,
    on_radar    boolean NOT NULL DEFAULT false,   -- visible to nearby collectors
    on_browse   boolean NOT NULL DEFAULT false,   -- listed in 훔쳐보기 for everyone
    page_no     integer,                          -- page shown publicly (NULL = cover only)
    snapshot    jsonb,                            -- frozen public copy of that page
    revision    uuid NOT NULL DEFAULT gen_random_uuid(),
    updated_at  timestamptz NOT NULL DEFAULT now(),
    expires_at  timestamptz
);
CREATE INDEX diary_shares_browse ON diary_shares(updated_at DESC) WHERE on_browse;

CREATE TABLE guestbook (
    diary_id   uuid NOT NULL REFERENCES diaries(id) ON DELETE CASCADE,
    visitor_id uuid NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    note       text NOT NULL CHECK (length(note) BETWEEN 1 AND 300),
    updated_at timestamptz NOT NULL DEFAULT now(),
    PRIMARY KEY (diary_id, visitor_id)
);
CREATE INDEX guestbook_visitor ON guestbook(visitor_id);

CREATE TABLE diary_visits (
    visitor_id uuid NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    diary_id   uuid NOT NULL REFERENCES diaries(id) ON DELETE CASCADE,
    visited_at timestamptz NOT NULL DEFAULT now(),
    PRIMARY KEY (visitor_id, diary_id)
);

-- ------------------------------------------------------- friends/messages
CREATE TABLE friendships (
    id           uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    user_a       uuid NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    user_b       uuid NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    requested_by uuid NOT NULL,
    status       text NOT NULL CHECK (status IN ('pending', 'accepted', 'closed')),
    updated_at   timestamptz NOT NULL DEFAULT now(),
    CHECK (user_a < user_b AND requested_by IN (user_a, user_b)),
    UNIQUE (user_a, user_b)
);
CREATE INDEX friendships_b ON friendships(user_b);

CREATE TABLE messages (
    id            uuid PRIMARY KEY,                 -- client-generated for idempotent retries
    friendship_id uuid NOT NULL REFERENCES friendships(id) ON DELETE CASCADE,
    sender_id     uuid NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    body          text NOT NULL CHECK (length(body) BETWEEN 1 AND 1000),
    sticker_id    text REFERENCES stickers(id) ON DELETE SET NULL,  -- "이 굿즈 질문"
    sent_at       timestamptz NOT NULL DEFAULT now()
);
CREATE INDEX messages_thread ON messages(friendship_id, sent_at DESC, id DESC);

-- --------------------------------------------------------------- presence
-- Radar presence. UNLOGGED: not written to WAL, never in backups, lost on
-- a crash. Coordinates are rounded to about 50 m and every row expires;
-- the API deletes expired rows every minute.
CREATE UNLOGGED TABLE presence (
    user_id     uuid PRIMARY KEY REFERENCES users(id) ON DELETE CASCADE,
    lease       uuid NOT NULL,
    latitude    numeric(7, 4) NOT NULL CHECK (latitude BETWEEN -90 AND 90),
    longitude   numeric(7, 4) NOT NULL CHECK (longitude BETWEEN -180 AND 180),
    radar       boolean NOT NULL DEFAULT true,     -- also look for others
    updated_at  timestamptz NOT NULL DEFAULT now(),
    expires_at  timestamptz NOT NULL
);
CREATE INDEX presence_expiry ON presence(expires_at);
