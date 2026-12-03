"""The search service's catalog on the v2 database, through its least-privilege role.

Builds a throwaway database from backend/db/migrations, applies
backend/db/grants.sql and connects as goodmorning_search. Uses TEST_DATABASE_URL
or GOODMORNING_ADMIN_DATABASE_URL as the admin connection; skipped without one.
"""
import os
import time
import uuid
from pathlib import Path

import numpy as np
import psycopg
import pytest
from psycopg import sql
from psycopg.conninfo import conninfo_to_dict, make_conninfo

from server import db
from server.goods import catalog

DATABASE = Path(__file__).resolve().parents[1] / 'db'
ADMIN_URL = os.getenv('TEST_DATABASE_URL') or os.getenv('GOODMORNING_ADMIN_DATABASE_URL')
PASSWORD = 'search-test-' + uuid.uuid4().hex


def prepare_role(admin, role):
    # Roles belong to the cluster, not the throwaway database. Never alter the
    # live search role when these tests run on a developer's server PC.
    admin.execute(sql.SQL('CREATE ROLE {} WITH LOGIN NOSUPERUSER NOCREATEDB NOCREATEROLE NOBYPASSRLS PASSWORD {}')
                  .format(sql.Identifier(role), sql.Literal(PASSWORD)))


@pytest.fixture
def search_database(monkeypatch):
    if not ADMIN_URL:
        pytest.skip('TEST_DATABASE_URL is not set')
    name = 'goodmorning_search_test_' + uuid.uuid4().hex[:12]
    role = 'gm_search_test_' + uuid.uuid4().hex[:12]
    with psycopg.connect(ADMIN_URL, autocommit=True) as admin:
        admin.execute(sql.SQL('CREATE DATABASE {}').format(sql.Identifier(name)))
        prepare_role(admin, role)
    admin_target = make_conninfo(**{**conninfo_to_dict(ADMIN_URL), 'dbname': name})
    try:
        with psycopg.connect(admin_target, autocommit=True) as setup:
            for path in sorted((DATABASE / 'migrations').glob('*.sql')):
                setup.execute(path.read_text(encoding='utf-8'))
            grants = (DATABASE / 'grants.sql').read_text(encoding='utf-8').replace('goodmorning_search', role)
            setup.execute(grants)
        search_target = make_conninfo(**{**conninfo_to_dict(admin_target), 'user': role, 'password': PASSWORD})
        monkeypatch.setattr(db, 'ROLE', role)
        monkeypatch.setenv('GOODMORNING_SEARCH_DATABASE_URL', search_target)
        db.close()
        yield admin_target
    finally:
        db.close()
        assert name.startswith('goodmorning_search_test_')
        with psycopg.connect(ADMIN_URL, autocommit=True) as admin:
            admin.execute(sql.SQL('DROP DATABASE {} WITH (FORCE)').format(sql.Identifier(name)))
            assert role.startswith('gm_search_test_')
            admin.execute(sql.SQL('DROP ROLE {}').format(sql.Identifier(role)))


def collect(query, title, url):
    product = {'source': '쿠팡', 'id': 'p-' + url.rsplit('/', 1)[-1], 'title': title, 'url': url,
               'image_url': 'https://image.coupang.com/a.jpg', 'price': 12000, 'affiliate': True}
    catalog.record_collection(query, 'config-1', [product], [{'source': '쿠팡', 'state': 'ok'}], time.time())


def test_search_role_records_and_reads_the_catalog(search_database):
    db.initialize()
    collect('포치타 키링', '포치타 키링 굿즈', 'https://www.coupang.com/vp/products/1')
    assert catalog.cached_sources('포치타 키링', 'config-1') == [{'source': '쿠팡', 'state': 'ok'}]
    found = catalog.candidates('포치타')
    assert [(item['title'], item['product_id'], item['source']) for item in found] == [('포치타 키링 굿즈', None, '쿠팡')]
    collect('포치타 키링', '포치타 키링 굿즈', 'https://www.coupang.com/vp/products/1')
    with psycopg.connect(search_database, autocommit=True) as admin:
        assert admin.execute('SELECT count(*) FROM catalog_raw_listings').fetchone()[0] == 2
        assert admin.execute('SELECT count(*) FROM catalog_offers').fetchone()[0] == 1
        assert admin.execute('SELECT count(*) FROM catalog_offer_history').fetchone()[0] == 1, 'same price, one history row'
        product = admin.execute("INSERT INTO products(title, status) VALUES ('포치타 키링', 'verified') RETURNING id").fetchone()[0]
        admin.execute('UPDATE catalog_offers SET product_id=%s', (product,))
    assert catalog.candidates('포치타')[0]['product_id'] == str(product)


def test_search_role_keeps_images_and_vectors(search_database):
    collect('디무', '디무 피규어', 'https://www.coupang.com/vp/products/2')
    offer = catalog.candidates('디무')[0]['offer_id']
    catalog.record_image(offer, 'https://image.coupang.com/a.jpg', 'catalog-images/a.webp', 'ab' * 32, 64, 48)
    assert catalog.image_record(offer)['width'] == 64
    vector = np.array([0.25, -0.5, 1.0], dtype='<f4').tobytes()
    catalog.record_vector(offer, 'text', 'rev-1', 'hash-1', 3, vector)
    assert catalog.vector(offer, 'text', 'rev-1', 'hash-1') == (3, vector)
    assert catalog.vector(offer, 'text', 'rev-1', 'other-hash') is None


def test_search_role_cannot_read_accounts(search_database):
    with psycopg.connect(search_database, autocommit=True) as admin:
        admin.execute("INSERT INTO users(kind, display_name) VALUES ('member', '비공개')")
    with db.connection() as con:
        with pytest.raises(psycopg.errors.InsufficientPrivilege):
            con.execute('SELECT display_name FROM users').fetchall()
    with db.connection() as con:
        with pytest.raises(psycopg.errors.InsufficientPrivilege):
            con.execute("DELETE FROM catalog_offers")
