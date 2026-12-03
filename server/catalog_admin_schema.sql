CREATE TABLE IF NOT EXISTS catalog_admin_audit (
 id uuid PRIMARY KEY,
 product_id text NOT NULL,
 action text NOT NULL CHECK(action IN ('create','update','retire')),
 before_data jsonb,
 after_data jsonb NOT NULL,
 created_at timestamptz NOT NULL DEFAULT now()
);
REVOKE ALL ON catalog_admin_audit FROM PUBLIC;
