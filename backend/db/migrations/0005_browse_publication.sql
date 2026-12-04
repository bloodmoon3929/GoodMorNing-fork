-- Keep the explicitly selected browse page independent of radar/friend sharing.
ALTER TABLE diary_shares
    ADD COLUMN browse_snapshot jsonb,
    ADD COLUMN browse_revision uuid,
    ADD COLUMN browse_updated_at timestamptz;

DROP INDEX diary_shares_browse;
CREATE INDEX diary_shares_browse ON diary_shares(browse_updated_at DESC)
    WHERE on_browse AND browse_snapshot IS NOT NULL;

-- A note left for friends or nearby collectors stays in that audience.
ALTER TABLE guestbook
    ADD COLUMN on_browse boolean NOT NULL DEFAULT false,
    DROP CONSTRAINT guestbook_pkey,
    ADD PRIMARY KEY (diary_id, visitor_id, on_browse);
