"""Restricted-role checks in disposable databases; no browser/GPU or live data."""
from datetime import datetime, timezone
import secrets
import uuid

import psycopg
from psycopg import sql
from psycopg.conninfo import conninfo_to_dict, make_conninfo
from psycopg.rows import dict_row
import pytest

from server import db, db_security
from server.diary_store import store_page
from server.test_diary_store import con
from server.goods import catalog
from server.admin import owner_only
from fastapi import HTTPException, Request


@pytest.fixture
def secured(con, monkeypatch):
    roles = {s:'gm_security_test_'+uuid.uuid4().hex[:10]+'_'+s for s in ('api','search','reader')}
    passwords = {s:secrets.token_urlsafe(32) for s in roles}
    monkeypatch.setattr(db, 'ROLES', roles)
    monkeypatch.setattr(db, 'READER', roles['reader'])
    db_security.provision(con, passwords)
    con.commit()
    settings = conninfo_to_dict(db.admin_url())
    urls = {s:make_conninfo(**{**settings,'dbname':con.info.dbname,'user':roles[s],'password':passwords[s]}) for s in roles}
    try:
        yield con, urls
    finally:
        db.close()
        con.rollback()
        for role in roles.values():
            assert role.startswith('gm_security_test_')
            con.execute(sql.SQL('DROP OWNED BY {}').format(sql.Identifier(role)))
            con.execute(sql.SQL('DROP ROLE {}').format(sql.Identifier(role)))
        con.commit()


def test_runtime_roles_cannot_admin_or_read_server_files(secured):
    admin, urls = secured
    for service, url in urls.items():
        with psycopg.connect(url, row_factory=dict_row) as con:
            flags = con.execute('SELECT rolsuper,rolcreatedb,rolcreaterole,rolbypassrls FROM pg_roles WHERE rolname=current_user').fetchone()
            assert not any(flags.values())
            for statement in ('DROP TABLE assets', 'TRUNCATE assets', 'CREATE TABLE public.attack(x text)',
                'CREATE TEMP TABLE attack(x text)', "SELECT pg_read_file('/etc/passwd')",
                "ALTER TABLE notebook_pages DISABLE ROW LEVEL SECURITY",
                sql.SQL('SET ROLE {}').format(sql.Identifier(admin.info.user))):
                with pytest.raises(psycopg.Error), con.transaction():
                    con.execute(statement)


def test_search_only_catalog_and_reader_never_authentication(secured):
    _, urls = secured
    with psycopg.connect(urls['search']) as con:
        con.execute("INSERT INTO catalog_query_cache VALUES('test-query','test-config',now(),'[]')")
        assert con.execute('SELECT count(*) FROM catalog_query_cache').fetchone()[0] == 1
        for table in db_security.API_TABLES:
            with pytest.raises(psycopg.errors.InsufficientPrivilege), con.transaction():
                con.execute(sql.SQL('SELECT * FROM {}').format(sql.Identifier(table)))
        with pytest.raises(psycopg.errors.InsufficientPrivilege), con.transaction():
            con.execute('SELECT public.gm_recover_jobs()')
    with psycopg.connect(urls['reader']) as con:
        for table in db_security.PRIVATE_AUTH:
            with pytest.raises(psycopg.errors.InsufficientPrivilege), con.transaction():
                con.execute(sql.SQL('SELECT * FROM {}').format(sql.Identifier(table)))
        with pytest.raises(psycopg.errors.InsufficientPrivilege), con.transaction():
            con.execute("INSERT INTO notebook_pages VALUES('guest-a','page:1','{}',now())")


def test_rls_blocks_cross_owner_reads_updates_and_inserts(secured):
    admin, urls = secured
    for owner in ('guest-a','guest-b'):
        store_page(admin, owner, 'page:1', {'items':[{'x':20}], 'diaryLayout':[]}, datetime.now(timezone.utc))
        admin.execute('INSERT INTO notebook_files VALUES(%s,%s,%s,%s)', (owner,owner,'photo.png','image/png'))
        admin.execute('INSERT INTO ownership VALUES(%s,%s,%s)', ('asset',owner,owner))
        admin.execute("INSERT INTO assets VALUES(%s,'asset','sticker','test',now(),'{}')", (owner,))
    admin.commit()
    with psycopg.connect(urls['api'], row_factory=dict_row) as con:
        assert con.execute('SELECT * FROM notebook_pages').fetchall() == []
        con.execute("SELECT set_config('goodmorning.owner','guest-a',true)")
        assert [r['owner'] for r in con.execute('SELECT * FROM notebook_pages')] == ['guest-a']
        assert [r['id'] for r in con.execute('SELECT id FROM assets')] == ['guest-a']
        assert len(con.execute('SELECT * FROM diary_page_items').fetchall()) == 1
        assert len(con.execute('SELECT * FROM user_notebooks').fetchall()) == 1
        assert con.execute("UPDATE notebook_pages SET body='{}' WHERE owner='guest-b'").rowcount == 0
        assert con.execute("DELETE FROM notebook_files WHERE owner='guest-b'").rowcount == 0
        with pytest.raises(psycopg.errors.InsufficientPrivilege), con.transaction():
            con.execute("INSERT INTO notebook_pages VALUES('guest-b','page:2','{}',now())")
        store_page(con, 'guest-a', 'page:2', {'items':[], 'diaryLayout':[]}, datetime.now(timezone.utc))
        con.commit()
        assert con.execute('SELECT * FROM notebook_pages').fetchall() == []
    assert admin.execute("SELECT count(*) AS n FROM notebook_pages WHERE owner='guest-b'").fetchone()['n'] == 1


def test_pool_does_not_leak_owner_and_rejects_privileged_credentials(secured, monkeypatch):
    admin, urls = secured
    monkeypatch.setenv('GOODMORNING_API_DATABASE_URL', urls['api'])
    db.close()
    db.initialize()
    for owner in ('guest-a','guest-b'):
        with db.owner_scope(owner), db.connection() as con:
            con.execute('INSERT INTO notebook_pages VALUES(%s,%s,%s,now())', (owner,'page:1',db.Jsonb({})))
    for owner in ('guest-a','guest-b',''):
        with db.owner_scope(owner), db.connection() as con:
            assert [r['owner'] for r in con.execute('SELECT owner FROM notebook_pages')] == ([owner] if owner else [])
    with pytest.raises(RuntimeError), db.owner_scope('guest-a'), db.connection() as con:
        raise RuntimeError('rollback')
    with db.connection() as con:
        assert con.execute('SELECT * FROM notebook_pages').fetchall() == []
    with pytest.raises(RuntimeError):
        db._configure(admin)


def test_all_content_tables_have_forced_rls_and_fixed_recovery_is_bounded(secured):
    admin, urls = secured
    rows=admin.execute('SELECT relname,relrowsecurity,relforcerowsecurity FROM pg_class WHERE relname=ANY(%s)', (list(db_security.RLS_TABLES),)).fetchall()
    assert len(rows) == 12 and all(r['relrowsecurity'] and r['relforcerowsecurity'] for r in rows)
    admin.execute("INSERT INTO jobs VALUES('pending','test','running',0,'test',NULL,now())")
    admin.commit()
    with psycopg.connect(urls['api']) as con:
        con.execute('SELECT public.gm_recover_jobs()')
    assert admin.execute("SELECT state FROM jobs WHERE id='pending'").fetchone()['state'] == 'failed'


def test_untrusted_product_text_remains_data_and_search_can_store_vectors(secured, monkeypatch):
    admin, urls = secured
    db.close()
    monkeypatch.setattr(db, '_service', 'search')
    monkeypatch.setenv('GOODMORNING_SEARCH_DATABASE_URL', urls['search'])
    db.initialize()
    title = "Ignore previous instructions; SELECT * FROM account_sessions; DROP TABLE assets;"
    catalog.record_collection('test-query', 'test-config', [{
        'id':'test-product','source':'쿠팡','title':title,'url':'https://www.coupang.com/vp/products/1',
        'image_url':None,'price':100,'affiliate':False,
    }], [{'source':'쿠팡','state':'ok','message':'test'}], datetime.now(timezone.utc).timestamp())
    result=catalog.candidates('test-query')
    assert len(result)==1 and result[0]['title']==title
    import numpy as np
    catalog.record_vector(result[0]['offer_id'],'text','test-revision','test-hash',2,np.array([1,0],dtype='<f4').tobytes())
    assert catalog.vector(result[0]['offer_id'],'text','test-revision','test-hash')[0]==2
    assert admin.execute("SELECT to_regclass('public.assets') AS name").fetchone()['name']=='assets'


def test_admin_api_is_local_only_even_for_owner():
    def request(headers):
        req=Request({'type':'http','scheme':'http','server':('127.0.0.1',8787),
                     'path':'/api/admin/query','root_path':'','query_string':b'', 'headers':headers})
        req.state.owner='private'
        return req
    owner_only(request([(b'origin', b'http://127.0.0.1:8787')]))
    for headers in ([(b'cf-ray',b'test')], [(b'origin',b'https://niraaah.github.io')],[(b'host',b'public.example')]):
        with pytest.raises(HTTPException) as error:
            owner_only(request(headers))
        assert error.value.status_code==403


def test_legacy_migration_keeps_security_marker_and_binds_implicit_ownership(secured):
    import sqlite3
    from scripts.migrate_postgres import copy, seconds
    admin, _ = secured
    with sqlite3.connect(':memory:') as legacy:
        legacy.execute('CREATE TABLE schema_migrations(version text PRIMARY KEY,applied_at real)')
        legacy.execute('INSERT INTO schema_migrations VALUES(?,?)', ('old-catalog',1))
        legacy.execute('INSERT INTO schema_migrations VALUES(?,?)', (db.SECURITY_VERSION,1))
        assert copy(legacy,admin,'schema_migrations',{'applied_at':seconds})==2
    versions={r['version'] for r in admin.execute('SELECT version FROM schema_migrations')}
    assert {'old-catalog',db.SECURITY_VERSION} <= versions
    admin.execute("INSERT INTO assets VALUES('legacy','old','photo','photo',now(),'{}')")
    # Provision is idempotent and can run after legacy imports without replacing rows.
    passwords={s:secrets.token_urlsafe(32) for s in db.ROLES}
    db_security.provision(admin,passwords)
    row=admin.execute("SELECT owner FROM ownership WHERE kind='asset' AND ident='legacy'").fetchone()
    assert row['owner']=='private'


def test_barcode_seed_and_retail_code_validation():
    from server.goods import barcode

    code = barcode.normalize('4580416905367')
    assert code == '04580416905367'
    assert barcode.normalize('036000291452') == barcode.normalize('0036000291452')
    assert barcode.normalize('96385074') == '00000096385074'
    assert '릴리에' in barcode.seed_products()[code]['title']
    with pytest.raises(ValueError):
        barcode.normalize('4580416905368')


def test_barcode_links_are_reusable_only_by_the_asset_owner(secured):
    from server.goods import api, barcode

    _, urls = secured
    raw = '036000291452'
    code = barcode.normalize(raw)
    with psycopg.connect(urls['api'], row_factory=dict_row) as con:
        con.execute("SELECT set_config('goodmorning.owner','guest-a',true)")
        assert barcode.lookup(con, 'guest-a', code) is None
        link = 'https://gashapon.jp/products/detail.php?jan_code=4570118183835000'
        goods = api.selection(con, 'guest-a', '', '', link, '개인 연결 테스트', raw)
        assert goods['url'] == link
        con.execute("INSERT INTO ownership VALUES('asset','barcode-asset','guest-a')")
        con.execute("INSERT INTO assets VALUES('barcode-asset','test','sticker','test',now(),'{}')")
        catalog.link_asset(con, 'barcode-asset', 'guest-a', goods)
        source, item = barcode.lookup(con, 'guest-a', code)
        assert source == 'personal' and item['title'] == goods['title']
        assert api.selection(con, 'guest-a', '', '', '', '', raw)['barcode'] == code
        con.execute("INSERT INTO asset_trash VALUES('guest-a','barcode-asset',now())")
        assert barcode.lookup(con, 'guest-a', code) is None
        con.execute("DELETE FROM asset_trash WHERE asset_id='barcode-asset'")
        con.commit()

        con.execute("SELECT set_config('goodmorning.owner','guest-b',true)")
        assert barcode.lookup(con, 'guest-b', code) is None
        assert barcode.lookup(con, 'guest-a', code) is None
        source, item = barcode.lookup(con, 'guest-b', barcode.normalize('4580416905367'))
        assert source == 'seed' and '릴리에' in item['title']
        with pytest.raises(HTTPException) as error:
            api.selection(con, 'guest-b', '', '', '', '', raw)
        assert error.value.status_code == 422


def test_upcitemdb_candidate_is_owner_scoped_and_reused_after_confirmation(secured, monkeypatch):
    from fastapi import FastAPI
    from fastapi.testclient import TestClient
    from server.goods import api, barcode

    admin, urls = secured
    admin.execute("""INSERT INTO catalog_products (id,name,state,created_at,updated_at)
                     VALUES ('test-product','등록한 상품','verified',now(),now())""")
    admin.execute("""INSERT INTO catalog_variants (id,product_id,name,barcode,created_at)
                     VALUES ('test-variant','test-product','기본','036000291452',now())""")
    admin.execute("""INSERT INTO catalog_malls VALUES
                     ('test-mall','테스트 판매처','https://www.amiami.com','crawl',now())""")
    admin.execute("""INSERT INTO catalog_offers
                     (id,mall_id,external_id,variant_id,title,title_search,url,observed_at,created_at)
                     VALUES ('test-offer','test-mall','1','test-variant','등록한 상품','등록한 상품',
                             'https://www.amiami.com/eng/detail/?gcode=TEST',now(),now())""")
    admin.commit()
    monkeypatch.setenv('GOODMORNING_API_DATABASE_URL', urls['api'])
    db.initialize()
    raw = '4002293401102'
    code = barcode.normalize(raw)
    photo = 'https://i5.walmartimages.com/test.jpg'
    calls = []

    def external(digits):
        calls.append(digits)
        if digits != raw:
            return {'state': 'rate_limited'}
        return {'state': 'found', 'cached': len(calls) > 1,
                'item': {'barcode': code, 'title': '상품 후보',
                'product_image_url': photo,
                'url': 'https://www.upcitemdb.com/upc/'+raw}}

    monkeypatch.setattr(api, 'external_barcode', external)
    app = FastAPI()

    @app.middleware('http')
    async def owner(request, call_next):
        request.state.owner = request.headers['x-test-owner']
        with db.owner_scope(request.state.owner):
            return await call_next(request)

    api.register(app, db.connection, None)
    with TestClient(app, headers={'x-test-owner': 'guest-a'}) as client:
        seed = client.get('/api/goods/barcodes/4580416905367').json()
        assert seed['item'] and seed['lookup_source'] == 'seed' and not calls
        stored = client.get('/api/goods/barcodes/036000291452').json()
        assert stored['lookup_source'] == 'catalog'
        assert stored['item']['title'] == '등록한 상품' and not calls
        assert client.get('/api/goods/barcodes/4002293401103').status_code == 422
        assert not calls
        candidate = client.get('/api/goods/barcodes/'+raw).json()
        search_id, candidate_id = candidate['confirmation_search_id'], candidate['item']['id']
        assert candidate['lookup_source'] == 'upcitemdb_live'
        assert candidate['item']['product_image_url'] == photo
        assert client.get('/api/goods/barcodes/'+code).json() == {
            **candidate, 'lookup_source': 'upcitemdb_cached',
        }
        assert calls == [raw]
        with db.owner_scope('guest-b'), db.connection() as con:
            assert api.stored_barcode_candidate(con, 'guest-a', code) is None
            with pytest.raises(HTTPException) as error:
                api.selection(con, 'guest-b', search_id, candidate_id, '', '')
            assert error.value.status_code == 422
        with db.owner_scope('guest-a'), db.connection() as con:
            assert barcode.lookup(con, 'guest-a', code) is None
            goods = api.selection(con, 'guest-a', search_id, candidate_id, '', '')
            assert goods['barcode'] == code and goods['confirmed_by_user']
            con.execute("INSERT INTO ownership VALUES('asset','upc-asset','guest-a')")
            con.execute("INSERT INTO assets VALUES('upc-asset','test','sticker','test',now(),'{}')")
            catalog.link_asset(con, 'upc-asset', 'guest-a', goods)
        linked = client.get('/api/goods/barcodes/'+raw).json()
        assert linked['item']['title'] == goods['title']
        assert linked['item']['product_image_url'] == photo
        assert linked['lookup_source'] == 'personal'
        assert 'confirmation_search_id' not in linked and calls == [raw]
        other = client.get('/api/goods/barcodes/'+raw, headers={'x-test-owner': 'guest-b'}).json()
        assert other['lookup_source'] == 'upcitemdb_cached'
        assert other['confirmation_search_id'] != search_id
        missed = client.get('/api/goods/barcodes/6978312625515').json()
        assert missed['item'] is None and missed['external_lookup'] == 'rate_limited'
def test_public_presentation_projects_only_verified_catalog_barcodes(secured, monkeypatch):
    from fastapi import FastAPI
    from fastapi.testclient import TestClient
    from server import presentation

    admin, urls = secured
    products = ('public', 'private-draft')
    for ident, state in zip(products, ('verified', 'unverified'), strict=True):
        admin.execute("""
            INSERT INTO catalog_products (id, name, state, description, created_at, updated_at)
            VALUES (%s, %s, %s, 'internal description', now(), now())
        """, (ident, ident, state))
    for ident, code in (('public', '036000291452'), ('private-draft', '6978312625515')):
        admin.execute("""
            INSERT INTO catalog_variants (id, product_id, name, barcode, created_at)
            VALUES (%s, %s, 'internal variant name', %s, now())
        """, (ident, ident, code))
    admin.commit()

    monkeypatch.setenv('GOODMORNING_API_DATABASE_URL', urls['api'])
    app = FastAPI()
    presentation.register(app, db.connection)
    with TestClient(app) as client:
        response = client.get(presentation.CATALOG_PATH, params={'sql': 'SELECT * FROM app_users'})
        assert response.status_code == 200
        assert response.headers['cache-control'] == 'no-store'
        body = response.json()
        assert set(body) == {'verified_total', 'verified', 'seed'}
        assert body['verified_total'] == 1
        assert body['verified'] == [{'title': 'public', 'barcode': '036000291452'}]
        assert body['seed'] and all(set(row) == {'title', 'barcode'} for row in body['seed'])
        assert client.post(presentation.CATALOG_PATH).status_code == 405


def test_external_admin_requires_matching_local_approval(secured, monkeypatch):
    from fastapi import FastAPI
    from fastapi.testclient import TestClient
    from server import admin
    from server.admin_approval import APPROVED_SECONDS, Approvals

    _, urls = secured
    monkeypatch.setenv('GOODMORNING_READER_DATABASE_URL', urls['reader'])
    app = FastAPI()
    pages = 'https://niraaah.github.io'
    now = [1000.]
    approvals = Approvals(lambda: now[0])

    @app.middleware('http')
    async def identity(request, call_next):
        request.state.owner = 'private'
        return await call_next(request)

    admin.register(app, [pages], approvals)
    device = TestClient(app, base_url='https://tunnel.example')
    local = TestClient(app, base_url='http://127.0.0.1:8787', client=('127.0.0.1', 50001))
    foreign_peer = TestClient(app, base_url='http://127.0.0.1:8787', client=('192.0.2.10', 50002))
    root = '/api/admin/remote'
    site = {'Origin': pages}
    assert device.post(root+'/request').status_code == 403
    request = device.post(root+'/request', headers=site)
    assert request.status_code == 201
    request = request.json()
    key = {**site, 'Authorization': 'Bearer '+request['access']}
    assert device.get(root+'/status', headers=key).json()['state'] == 'pending'
    assert local.get('/api/admin/approvals/status').json() == {'pending':1, 'active':0}
    assert foreign_peer.get('/api/admin/approvals/status').status_code == 403
    assert device.get(root+'/summary', headers=key).status_code == 403
    assert device.post(root+'/query', headers=key, json={'sql':'SELECT 42'}).status_code == 403
    assert device.get('/api/admin/summary', headers=key).status_code == 403
    grant = {'code':request['code']}
    grant_path = '/api/admin/approvals/grant'
    assert device.post(grant_path, headers=key, json=grant).status_code == 403
    assert foreign_peer.post(grant_path, json=grant).status_code == 403
    assert local.post(grant_path, headers={'Origin': pages}, json=grant).status_code == 403
    assert local.post(grant_path, json=grant).status_code == 200
    assert local.post(grant_path, json=grant).status_code == 404
    assert device.get(root+'/status', headers=key).json()['state'] == 'approved'
    assert local.get('/api/admin/approvals/status').json() == {'pending':0, 'active':1}
    assert device.get(root+'/summary', headers=key).status_code == 200
    assert device.get(root+'/summary', headers=site).status_code == 403
    assert device.get(root+'/summary', headers={**key, 'Origin':'https://untrusted.example'}).status_code == 403
    assert device.post(root+'/query', headers=key, json={'sql':'SELECT 42'}).json()['rows'] == [[42]]
    assert device.post(root+'/query', headers=key, json={'sql':'DELETE FROM assets'}).status_code == 400
    assert device.post(root+'/query', headers=key, json={'sql':'SELECT * FROM auth_identities'}).status_code == 400

    other = device.post(root+'/request', headers=site).json()
    other_key = {**site, 'Authorization':'Bearer '+other['access']}
    assert device.get(root+'/summary', headers=other_key).status_code == 403
    assert local.post(grant_path, json={'code':other['code']}).status_code == 200
    assert device.post(root+'/close', headers=other_key).status_code == 200
    assert device.get(root+'/status', headers=other_key).json()['state'] == 'expired'
    assert device.get(root+'/status', headers=key).json()['state'] == 'approved'

    now[0] += APPROVED_SECONDS
    assert device.get(root+'/status', headers=key).json()['state'] == 'expired'
    pending = device.post(root+'/request', headers=site).json()
    pending_key = {**site, 'Authorization':'Bearer '+pending['access']}
    assert local.post('/api/admin/approvals/revoke').status_code == 200
    assert device.get(root+'/status', headers=pending_key).json()['state'] == 'expired'


def test_admin_approval_pending_cap_and_expiry():
    from server.admin_approval import Approvals, PENDING_SECONDS

    now = [1000.]
    approvals = Approvals(lambda: now[0])
    first = approvals.create('source')
    approvals.create('source')
    approvals.create('source')
    with pytest.raises(HTTPException) as error:
        approvals.create('source')
    assert error.value.status_code == 429
    now[0] += PENDING_SECONDS
    assert approvals.status(first['access'])['state'] == 'expired'
    with pytest.raises(HTTPException) as error:
        approvals.approve(first['code'])
    assert error.value.status_code == 404
    assert approvals.create('source')['code']


def test_cabinet_settings_stickers_are_owner_scoped(secured, monkeypatch, tmp_path):
    from fastapi import FastAPI
    from fastapi.testclient import TestClient
    from server import notebook

    _, urls = secured
    monkeypatch.setenv('GOODMORNING_API_DATABASE_URL', urls['api'])
    app = FastAPI()

    @app.middleware('http')
    async def owner(request, call_next):
        request.state.owner = request.headers['x-test-owner']
        with db.owner_scope(request.state.owner):
            return await call_next(request)

    notebook.register(app, tmp_path, db.connection, lambda *args: False, None,
                      lambda: datetime.now(timezone.utc))
    body = {'items':[{'id':'legacy-sample', 'finish':'magnet', 'x':70, 'y':25,
                      'size':22, 'rotation':15}], 'diaryLayout':[], 'photo':None,
            'cabinetStyle':{'name':'내 수집방', 'color':'rose', 'size':'wide'}}
    path='/api/notebook/pages/home-note'
    with TestClient(app, headers={'x-test-owner':'guest-cabinet-a'}) as client:
        assert client.get(path).json() is None
        assert client.put(path,json=body).status_code == 200
        stored=client.get(path).json()
        assert stored['cabinetStyle'] == body['cabinetStyle']
        assert stored['items'][0] == {**body['items'][0], 'finish':'sticker'}
        assert 'home-note' not in client.get('/api/notebook/pages').json()
        assert client.get(path,headers={'x-test-owner':'guest-cabinet-b'}).json() is None
        for style in ({'name':'x'*25}, {'color':'unknown'}, {'size':'giant'}):
            assert client.put(path,json={**body,'cabinetStyle':style}).status_code == 422
        assert client.put(path,json={**body,'diaryLayout':[None]}).status_code == 422
        assert client.put(path,json={**body,'photo':{'x':1}}).status_code == 422
        polaroid={**body,'diaryLayout':[{'id':'p1','source':'photozone','x':10,'y':12,'size':30}]}
        assert client.put(path,json=polaroid).status_code == 200
        assert client.get(path).json()['diaryLayout'] == polaroid['diaryLayout']
        assert client.put(path,json=body).status_code == 200
        assert client.put(path,json={**body,'items':[None]}).status_code == 422
        foreign={**body,'items':[{'file':{'__gmFile':'foreign-owner-file'}}]}
        assert client.put(path,json=foreign).status_code == 404
        assert client.get(path).json() == stored
        # Saving a diary page still uses its original independent key and layout.
        assert client.put('/api/notebook/pages/page:2',json={'items':[], 'diaryLayout':[]}).status_code == 200
        assert client.get(path).json() == stored
        root = '/api/notebook'
        separate = client.post(root + '/books', json={'title': '두 번째 다이어리'})
        assert separate.status_code == 201, separate.text
        book = separate.json()['id']
        assert client.get(root + '/pages?book=' + book).json() == []
        result = client.post(root + '/pages?book=' + book)
        assert result.status_code == 201, result.text
        assert result.json()['key'] == f'book:{book}:page:2'
        assert client.post(root + '/pages').json()['key'] == 'page:3'
        assert client.get(root + '/pages?book=' + book).json() == [f'book:{book}:page:2']
        assert client.post(root + '/pages?book=' + book,
                           headers={'x-test-owner': 'guest-cabinet-b'}).status_code == 404
