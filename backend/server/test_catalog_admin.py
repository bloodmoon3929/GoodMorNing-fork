"""Product CRUD and authorization in disposable DBs; never touches live rows."""
from contextlib import contextmanager
import secrets
from uuid import uuid4

import psycopg
from psycopg import sql
from psycopg.conninfo import conninfo_to_dict, make_conninfo
from fastapi import FastAPI, HTTPException
from fastapi.testclient import TestClient
from pydantic import ValidationError
import pytest

from server import db, catalog_admin as catalog, catalog_admin_db as storage, social_auth
from server.admin import approval_console_only
from server.catalog_access import CatalogAccess
from server.goods import barcode
from server.test_diary_store import con
from server.test_db_security import secured


@pytest.fixture
def setup(secured, monkeypatch, tmp_path):
    con, urls = secured
    role = 'gm_catalog_test_' + uuid4().hex[:12]
    password = secrets.token_urlsafe(32)
    storage.provision(con, password, role)
    con.commit()
    address = make_conninfo(**{**conninfo_to_dict(db.admin_url()), 'dbname': con.info.dbname, 'user': role, 'password': password})
    monkeypatch.setattr(storage, 'ROLE', role)
    monkeypatch.setenv('GOODMORNING_CATALOG_ADMIN_DATABASE_URL', address)
    monkeypatch.setenv('GOODMORNING_API_DATABASE_URL', urls['api'])
    monkeypatch.setattr(db, 'data_dir', lambda: tmp_path)
    try:
        yield con, address
    finally:
        con.rollback()
        con.execute(sql.SQL('DROP OWNED BY {}').format(sql.Identifier(role)))
        con.execute(sql.SQL('DROP ROLE {}').format(sql.Identifier(role)))
        con.commit()


def product(**changes):
    return catalog.Product(**{'name': '테스트 굿즈', 'barcode': '036000291452', 'state': 'verified', **changes})


def test_product_role_cannot_access_accounts_or_destroy_rows(setup):
    _, address = setup
    with psycopg.connect(address) as con:
        for statement in (
            'SELECT * FROM app_users', 'SELECT * FROM auth_identities',
            'SELECT * FROM account_profiles', 'SELECT * FROM account_sessions',
            'SELECT * FROM oauth_attempts', 'SELECT * FROM notebook_pages',
            'SELECT * FROM catalog_admin_audit', 'DELETE FROM catalog_products',
            'UPDATE account_sessions SET revoked_at=now()',
            'TRUNCATE catalog_variants', 'CREATE TABLE public.attack(x int)',
            'CREATE TEMP TABLE attack(x int)', "SELECT pg_read_file('/etc/passwd')",
            'SELECT public.gm_recover_jobs()',
        ):
            with pytest.raises(psycopg.Error), con.transaction():
                con.execute(statement)


def test_crud_lookup_optimistic_lock_and_restore(setup):
    admin, _ = setup
    with storage.connection() as con:
        saved = catalog.save(con, product())
    with db.owner_scope('guest-test'), db.connection() as con:
        source, item = barcode.lookup(con, 'guest-test', barcode.normalize('036000291452'))
        assert source == 'catalog' and item['title'] == '테스트 굿즈'
        assert item['url'].startswith('https://search.shopping.naver.com/')
    with storage.connection() as con:
        updated = catalog.save(con, product(variant_id=saved['variant_id'], version=saved['version'], name='수정한 굿즈', url='https://www.amiami.com/eng/detail/?gcode=TEST'))
    with pytest.raises(HTTPException) as error, storage.connection() as con:
        catalog.save(con, product(variant_id=saved['variant_id'], version=saved['version']))
    assert error.value.status_code == 409
    with pytest.raises(HTTPException) as error, storage.connection() as con:
        catalog.retire(con, catalog.Retire(variant_id=updated['variant_id'], version=updated['version'], confirm_name='wrong'))
    assert error.value.status_code == 422
    with storage.connection() as con:
        catalog.retire(con, catalog.Retire(variant_id=updated['variant_id'], version=updated['version'], confirm_name='수정한 굿즈'))
    with storage.connection() as con:
        assert catalog.listing(con, catalog.Filter())['items'] == []
        row = catalog.listing(con, catalog.Filter(include_retired=True))['items'][0]
        assert row['state'] == 'retired'
    with db.owner_scope('guest-test'), db.connection() as con:
        assert barcode.lookup(con, 'guest-test', barcode.normalize('036000291452')) is None
    with storage.connection() as con:
        catalog.save(con, product(variant_id=row['variant_id'], version=row['version']))
    assert admin.execute('SELECT count(*) AS n FROM catalog_admin_audit').fetchone()['n'] == 4
    assert admin.execute('SELECT count(*) AS n FROM catalog_products').fetchone()['n'] == 1


def test_duplicate_gtin_alias_and_parameterized_search(setup):
    with storage.connection() as con:
        catalog.save(con, product(name="O'Reilly %_ <script>alert(1)</script>"))
    for code in ('036000291452', '00036000291452'):
        with pytest.raises(HTTPException) as error, storage.connection() as con:
            catalog.save(con, product(barcode=code))
        assert error.value.status_code == 409
    with storage.connection() as con:
        assert len(catalog.listing(con, catalog.Filter(query='%_'))['items']) == 1
        assert catalog.listing(con, catalog.Filter(query="' OR TRUE --"))['items'] == []


@pytest.mark.parametrize('changes', [{'barcode':'12345678'}, {'name':' '}, {'sql':'SELECT * FROM account_sessions'}, {'url':'javascript:alert(1)'}, {'url':'https://127.0.0.1/'}, {'url':'https://user:pass@naver.com'}, {'state':'retired'}])
def test_input_rejects_untrusted_fields_and_links(changes):
    with pytest.raises(ValidationError):
        product(**changes)


def test_persistent_account_grant_and_expired_enrollment(tmp_path):
    now = [1000.]
    path = tmp_path / 'catalog-admins.local.json'
    access = CatalogAccess(path, lambda: now[0])
    user = uuid4()
    entry = access.request(user)
    assert access.request(user)['code'] == entry['code']
    access.approve(entry['code'])
    assert CatalogAccess(path).allowed(user)
    other = access.request(uuid4())
    now[0] += 601
    with pytest.raises(HTTPException):
        access.approve(other['code'])
    access.revoke_all()
    assert not CatalogAccess(path).allowed(user)


def test_real_member_auth_grants_origin_expiry_and_revocation(setup, tmp_path):
    admin, _ = setup
    session, _ = social_auth.complete_identity(admin, 'google', 'synthetic-admin', 'Test', None)
    other, _ = social_auth.complete_identity(admin, 'kakao', 'synthetic-user', 'Other', None)
    user = social_auth.member_session(admin, session)['user_id']
    admin.commit()
    access = CatalogAccess(tmp_path / 'catalog-admins.local.json')
    app = FastAPI()
    secret = secrets.token_urlsafe(32)

    @app.middleware('http')
    async def identity(request, call_next):
        request.state.owner, request.state.member = social_auth.identify(request, secret, request.headers.get('origin') == 'https://app.example')
        return await call_next(request)

    catalog.register(app, ['https://app.example'], approval_console_only, access)
    remote = TestClient(app, base_url='https://tunnel.example')
    local = TestClient(app, base_url='http://127.0.0.1:8787', client=('127.0.0.1', 10000))
    headers = {'Origin':'https://app.example', 'Authorization':'Bearer '+session}
    root = catalog.ROOT
    assert remote.post(root+'/list', json={}).status_code == 403
    assert remote.post(root+'/list', headers=headers, json={}).status_code == 403
    request = remote.post(root+'/enroll', headers=headers).json()
    grant_path = '/api/admin/catalog-enrollment/approve'
    assert remote.post(grant_path, headers=headers, json={'code':request['code']}).status_code == 403
    assert local.post(grant_path, json={'code':request['code']}).status_code == 200
    assert access.allowed(user)
    assert remote.post(root+'/access', headers=headers).json() == {'allowed': True}
    assert remote.post(root+'/list', headers=headers, json={}).status_code == 200
    assert remote.post(root+'/list', headers={**headers, 'Origin':'https://evil.example'}, json={}).status_code == 403
    assert remote.post(root+'/list', headers={**headers, 'Authorization':'Bearer '+other}, json={}).status_code == 403
    saved = remote.post(root+'/save', headers=headers, json=product().model_dump(mode='json'))
    assert saved.status_code == 200
    assert set(saved.json()) == {'product_id','variant_id','name','maker','description','state','barcode','url','version','variants'}
    admin.execute('UPDATE account_sessions SET revoked_at=now() WHERE token_hash=%s', (social_auth.digest(session),))
    admin.commit()
    assert remote.post(root+'/list', headers=headers, json={}).status_code == 403
    session, _ = social_auth.complete_identity(admin, 'google', 'synthetic-admin', 'Test', None)
    admin.commit()
    headers['Authorization'] = 'Bearer ' + session
    assert remote.post(root+'/list', headers=headers, json={}).status_code == 200
    assert local.post('/api/admin/catalog-enrollment/revoke-all').status_code == 200
    assert remote.post(root+'/save', headers=headers, json=product().model_dump(mode='json')).status_code == 403


def test_transaction_rolls_back_if_permission_is_revoked(setup):
    admin, _ = setup
    with pytest.raises(HTTPException), storage.connection() as con:
        catalog.save(con, product())
        raise HTTPException(403, 'revoked before commit')
    assert admin.execute('SELECT count(*) AS n FROM catalog_products').fetchone()['n'] == 0
    assert admin.execute('SELECT count(*) AS n FROM catalog_admin_audit').fetchone()['n'] == 0
