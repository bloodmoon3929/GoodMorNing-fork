-- Stage 4: social login, profiles, withdrawal, goods and the catalog.
--
-- * product_links remember when they were added, so "the first link" of a
--   product is stable (barcode answers show it).
-- * One running photo search per collector, enforced by the database (the
--   Python API checked it in code).
-- * Members being withdrawn are found quickly by the maintenance task,
--   which retries erasures that could not finish at once.
-- * The public presentation list reads verified products by title.

ALTER TABLE product_links ADD COLUMN created_at timestamptz NOT NULL DEFAULT now();
CREATE INDEX product_links_order ON product_links(product_id, created_at, id);

CREATE UNIQUE INDEX goods_searches_one_running ON goods_searches(user_id) WHERE state = 'running';
CREATE INDEX goods_searches_created ON goods_searches(created_at);

CREATE INDEX users_deleting ON users(deletion_requested_at) WHERE deleting;

CREATE INDEX products_verified_title ON products(title) WHERE status = 'verified';
CREATE INDEX products_updated ON products(updated_at DESC, id);
