-- Cover design of each diary, chosen in the app beside the cover title.
ALTER TABLE diaries
    ADD COLUMN cover_design text NOT NULL DEFAULT 'forest'
    CHECK (cover_design IN ('forest', 'berry', 'navy', 'kraft', 'lavender'));
