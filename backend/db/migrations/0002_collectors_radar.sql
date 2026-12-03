-- Stage 3: collectors (교류) and radar (레이더).
--
-- * presence is rebuilt: the radar lease is the 32-character url-safe
--   token the app already sends, a position exists only after the first
--   update, and the row keeps what the Python registry kept in memory
--   (session, accuracy, last update, chosen deadline). Still UNLOGGED and
--   still deleted when expired. Coordinates keep at most 4 decimals (the
--   API stores them rounded to 3, about 100 m).
-- * presence_marks remembers recent starts (restart limit, capacity) and
--   the last "someone is nearby" alert across stop/start, like the Python
--   registry's starts/alerts maps. UNLOGGED too, cleaned with presence.
-- * messages keep the goods title a question was about (frozen at send
--   time, as the Python API stored it).

DROP TABLE presence;

CREATE UNLOGGED TABLE presence (
    user_id        uuid PRIMARY KEY REFERENCES users(id) ON DELETE CASCADE,
    session_hash   bytea NOT NULL CHECK (length(session_hash) = 32),
    lease          text NOT NULL CHECK (lease ~ '^[A-Za-z0-9_-]{32}$'),
    latitude       numeric(7, 4) CHECK (latitude BETWEEN -90 AND 90),
    longitude      numeric(7, 4) CHECK (longitude BETWEEN -180 AND 180),
    accuracy       double precision NOT NULL DEFAULT 250 CHECK (accuracy BETWEEN 0 AND 250),
    radar          boolean NOT NULL DEFAULT true,
    started_at     timestamptz NOT NULL DEFAULT now(),
    deadline       timestamptz,                 -- NULL: while the app keeps updating
    last_update_at timestamptz,
    updated_at     timestamptz NOT NULL DEFAULT now(),   -- last heartbeat
    expires_at     timestamptz NOT NULL,                 -- least(deadline, heartbeat + 90 s)
    CHECK ((latitude IS NULL) = (longitude IS NULL))
);
CREATE INDEX presence_expiry ON presence(expires_at);

CREATE UNLOGGED TABLE presence_marks (
    user_id    uuid PRIMARY KEY REFERENCES users(id) ON DELETE CASCADE,
    started_at timestamptz,
    alerted_at timestamptz
);

ALTER TABLE messages ADD COLUMN goods_title text CHECK (goods_title IS NULL OR length(goods_title) <= 300);

CREATE INDEX diary_visits_visitor ON diary_visits(visitor_id, visited_at DESC);
CREATE INDEX friendships_requester ON friendships(requested_by, updated_at);
