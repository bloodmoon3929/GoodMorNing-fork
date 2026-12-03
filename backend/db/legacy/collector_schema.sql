-- Account-owned opt-in snapshots and participant-only questions.
-- No presence or location records are stored in these tables.
CREATE TABLE IF NOT EXISTS collector_profiles (
    owner text PRIMARY KEY REFERENCES account_profiles(owner) ON DELETE CASCADE,
    public_id uuid NOT NULL UNIQUE,
    nickname text NOT NULL CHECK(length(nickname) BETWEEN 1 AND 24),
    snapshot jsonb,
    updated_at timestamptz NOT NULL DEFAULT now()
);

CREATE TABLE IF NOT EXISTS collector_friendships (
    id uuid PRIMARY KEY,
    owner_a text NOT NULL REFERENCES collector_profiles(owner) ON DELETE CASCADE,
    owner_b text NOT NULL REFERENCES collector_profiles(owner) ON DELETE CASCADE,
    requested_by text NOT NULL,
    status text NOT NULL CHECK(status IN ('pending', 'accepted', 'closed')),
    updated_at timestamptz NOT NULL DEFAULT now(),
    CHECK(owner_a < owner_b AND requested_by IN (owner_a, owner_b)),
    UNIQUE(owner_a, owner_b)
);
CREATE INDEX IF NOT EXISTS collector_friendships_owner_b ON collector_friendships(owner_b);

CREATE TABLE IF NOT EXISTS collector_messages (
    id uuid PRIMARY KEY,
    friendship uuid NOT NULL REFERENCES collector_friendships(id) ON DELETE CASCADE,
    sender text NOT NULL,
    message text NOT NULL CHECK(length(message) BETWEEN 1 AND 1000),
    goods_title text CHECK(length(goods_title) BETWEEN 1 AND 300),
    sent_at timestamptz NOT NULL DEFAULT now()
);
CREATE INDEX IF NOT EXISTS collector_messages_thread ON collector_messages(friendship, sent_at DESC, id DESC);

INSERT INTO schema_migrations VALUES('20261203_collectors_v1', now()) ON CONFLICT DO NOTHING;

CREATE TABLE IF NOT EXISTS collector_guestbook (
    diary_owner text NOT NULL REFERENCES collector_profiles(owner) ON DELETE CASCADE,
    visitor text NOT NULL REFERENCES collector_profiles(owner) ON DELETE CASCADE,
    visitor_name text NOT NULL CHECK(length(visitor_name) BETWEEN 1 AND 24),
    note text NOT NULL CHECK(length(note) BETWEEN 1 AND 300),
    updated_at timestamptz NOT NULL DEFAULT now(),
    PRIMARY KEY(diary_owner, visitor),
    CHECK(diary_owner <> visitor)
);
CREATE INDEX IF NOT EXISTS collector_guestbook_visitor ON collector_guestbook(visitor);

CREATE TABLE IF NOT EXISTS collector_visits (
    visitor text NOT NULL REFERENCES collector_profiles(owner) ON DELETE CASCADE,
    diary_owner text NOT NULL REFERENCES collector_profiles(owner) ON DELETE CASCADE,
    public_id uuid NOT NULL,
    diary_name text NOT NULL CHECK(length(diary_name) BETWEEN 1 AND 24),
    visited_at timestamptz NOT NULL DEFAULT now(),
    PRIMARY KEY(visitor, diary_owner),
    CHECK(visitor <> diary_owner)
);
CREATE INDEX IF NOT EXISTS collector_visits_diary_owner ON collector_visits(diary_owner);

-- Guestbook notes belong to one diary: '' is the first diary, otherwise the
-- 32-hex book id. Existing notes stay with the owner's first diary.
ALTER TABLE collector_guestbook ADD COLUMN IF NOT EXISTS diary text NOT NULL DEFAULT '';
ALTER TABLE collector_guestbook ADD COLUMN IF NOT EXISTS diary_title text;
ALTER TABLE collector_guestbook DROP CONSTRAINT IF EXISTS collector_guestbook_diary_check;
ALTER TABLE collector_guestbook ADD CONSTRAINT collector_guestbook_diary_check
    CHECK (diary ~ '^([0-9a-f]{32})?$' AND (diary_title IS NULL OR length(diary_title) BETWEEN 1 AND 24));
DO $$
BEGIN
    IF (SELECT array_length(conkey, 1) FROM pg_constraint
        WHERE conrelid = 'collector_guestbook'::regclass AND contype = 'p') = 2 THEN
        ALTER TABLE collector_guestbook DROP CONSTRAINT collector_guestbook_pkey;
        ALTER TABLE collector_guestbook ADD PRIMARY KEY (diary_owner, diary, visitor);
    END IF;
END $$;
INSERT INTO schema_migrations VALUES('20261204_guestbook_per_diary', now()) ON CONFLICT DO NOTHING;
