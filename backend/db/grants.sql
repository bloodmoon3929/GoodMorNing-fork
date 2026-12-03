-- Runtime privileges on the v2 database. Run by an administrator after
-- every `goodmorning-api migrate` (backend/scripts/v2_database.py grant).
-- Idempotent; a role that does not exist yet is skipped.
--
-- goodmorning_v2_api  Rust API and the Python AI worker: rows only, no DDL.
-- goodmorning_search  isolated search/crawler containers: read the product
--                     catalog, write only the public listing tables.
DO $$
DECLARE
    database_name text := current_database();
BEGIN
    EXECUTE format('REVOKE ALL ON DATABASE %I FROM PUBLIC', database_name);
    REVOKE CREATE ON SCHEMA public FROM PUBLIC;
    REVOKE ALL ON ALL TABLES IN SCHEMA public FROM PUBLIC;
    REVOKE ALL ON ALL SEQUENCES IN SCHEMA public FROM PUBLIC;

    IF EXISTS (SELECT 1 FROM pg_roles WHERE rolname = 'goodmorning_v2_api') THEN
        EXECUTE format('GRANT CONNECT ON DATABASE %I TO goodmorning_v2_api', database_name);
        GRANT USAGE ON SCHEMA public TO goodmorning_v2_api;
        GRANT SELECT, INSERT, UPDATE, DELETE ON ALL TABLES IN SCHEMA public TO goodmorning_v2_api;
        IF to_regclass('public._sqlx_migrations') IS NOT NULL THEN
            REVOKE INSERT, UPDATE, DELETE ON _sqlx_migrations FROM goodmorning_v2_api;
        END IF;
        GRANT USAGE, SELECT ON ALL SEQUENCES IN SCHEMA public TO goodmorning_v2_api;
    END IF;

    IF EXISTS (SELECT 1 FROM pg_roles WHERE rolname = 'goodmorning_search') THEN
        EXECUTE format('GRANT CONNECT ON DATABASE %I TO goodmorning_search', database_name);
        GRANT USAGE ON SCHEMA public TO goodmorning_search;
        REVOKE ALL ON ALL TABLES IN SCHEMA public FROM goodmorning_search;
        GRANT SELECT ON catalog_malls, catalog_offers, catalog_offer_history, catalog_collect_jobs,
            catalog_raw_listings, catalog_query_cache, catalog_query_offers, catalog_images,
            catalog_embeddings, products, product_barcodes TO goodmorning_search;
        GRANT INSERT, UPDATE ON catalog_malls, catalog_offers, catalog_offer_history, catalog_collect_jobs,
            catalog_raw_listings, catalog_query_cache, catalog_query_offers, catalog_images,
            catalog_embeddings TO goodmorning_search;
        GRANT USAGE ON SEQUENCE catalog_offer_history_id_seq, catalog_raw_listings_id_seq TO goodmorning_search;
    END IF;
END $$;
