"""Exercise radar, publication, friendship, and messages with restricted DB roles."""
from uuid import uuid4

from fastapi import FastAPI, Request
from fastapi.testclient import TestClient
from PIL import Image
import psycopg
import pytest

from server import collectors, db, nearby, social_auth
from server.goods import api as goods_api
from server.test_accounts import headers, member
from server.test_db_security import secured
from server.test_diary_store import con


@pytest.fixture
def service(secured, monkeypatch, tmp_path):
    admin, urls = secured
    monkeypatch.setenv('GOODMORNING_API_DATABASE_URL', urls['api'])
    monkeypatch.setattr(db, 'data_dir', lambda: tmp_path)
    db.close()
    nearby.registry.clear()
    app = FastAPI()

    @app.middleware('http')
    async def identity(request: Request, call_next):
        owner, signed_in = social_auth.identify(request, 'synthetic-only', True)
        request.state.owner, request.state.member = owner, signed_in
        with db.owner_scope(owner):
            return await call_next(request)

    nearby.attach(app)
    collectors.register(app, tmp_path)
    goods_api.register(app, db.connection, None)
    with TestClient(app) as http:
        yield http, admin, urls['api'], tmp_path
    nearby.registry.clear()
    db.close()


def nearby_at(http, token, longitude):
    auth = headers(token)
    start = http.post('/api/nearby/start', headers=auth, json={'consent': True, 'radar': True})
    assert start.status_code == 200
    lease = start.json()['lease']
    update = http.post('/api/nearby/update', headers=auth,
        json={'latitude': 37.5, 'longitude': longitude, 'accuracy': 32.0, 'lease': lease})
    assert update.status_code == 200
    assert 'owner' not in update.text
    return lease


def store_page(admin, root, owner):
    asset = 'asset-' + uuid4().hex[:12]
    path = root / 'assets' / asset
    path.mkdir(parents=True)
    Image.new('RGBA', (8, 8), 'orange').save(path / 'sticker.png')
    admin.execute("INSERT INTO ownership VALUES('asset',%s,%s)", (asset, owner))
    admin.execute("""INSERT INTO assets VALUES(%s,'디무','sticker','synthetic',now(),
        '{"goods":{"title":"디무 토이","url":"https://example.test/item"}}')""", (asset,))
    body = {'items': [{'preview': {'__gmAsset': asset, 'part': 'thumbnail'}, 'x': 40, 'y': 30}],
            'diaryLayout': [], 'private': 'never-return-this'}
    admin.execute('INSERT INTO notebook_pages VALUES(%s,%s,%s,now())',
                  (owner, 'page:2', db.Jsonb(body)))
    admin.commit()
    return asset


def test_publication_and_two_account_conversation(service):
    http, admin, _, root = service
    alice, a = member(admin, 'alice')
    bob, b = member(admin, 'bob')
    carol, _ = member(admin, 'carol')
    ah, bh, ch = map(headers, (alice, bob, carol))
    store_page(admin, root, b['owner'])
    assert http.get('/api/nearby/collectors').status_code == 403
    assert http.post('/api/collectors/publication', headers=ah, json={'page': 'home-note'}).status_code == 422
    assert http.post('/api/collectors/publication', headers=ah, json={'page': 'page:2'}).status_code == 404
    assert http.post('/api/collectors/publication', headers=bh, json={'page': 'page:2'}).status_code == 200
    assert http.get('/api/nearby/collectors', headers=ah).json() == []
    nearby_at(http, bob, 127.001)
    lease = nearby_at(http, alice, 127)
    cards = http.get('/api/nearby/collectors', headers=ah).json()
    assert len(cards) == 1 and set(cards[0]) == {'id', 'name'}
    assert http.get('/api/nearby/collectors', headers=bh).json() == []
    diary_url = '/api/collectors/diaries/' + cards[0]['id']
    assert http.get(diary_url, headers=ch).status_code == 404
    diary = http.get(diary_url, headers=ah).json()
    assert diary['state'] == 'available'
    assert diary['rows'][0]['goods_title'] == '디무 토이'
    image = diary['rows'][0]['image_path']
    assert http.get(image, headers=ch).status_code == 404
    assert http.get(image, headers=ah).headers['cache-control'] == 'private, no-store'
    assert b['owner'] not in str(diary) and 'never-return-this' not in str(diary)
    visits = http.get('/api/collectors/visits', headers=ah).json()
    assert len(visits) == 1 and visits[0]['id'] == cards[0]['id'] and visits[0]['available']
    notes = diary_url + '/guestbook'
    assert http.post(notes, headers=ch, json={'note': '비공개'}).status_code == 404
    written = http.post(notes, headers=ah, json={'note': '안녕하세요!'})
    assert written.status_code == 200, written.text
    assert written.json()['own_note'] == '안녕하세요!'
    received_notes = http.get('/api/collectors/guestbook', headers=bh).json()['entries']
    assert [note['note'] for note in received_notes] == ['안녕하세요!']
    assert received_notes[0]['diary_title'] and 'diary' not in received_notes[0]
    assert http.get(notes, headers=ah).json()['own_note'] == '안녕하세요!'
    assert http.post(notes, headers=ah, json={'note': ''}).json()['own_note'] == ''
    friend_url = f"/api/collectors/friends/{cards[0]['id']}/request"
    assert http.post(friend_url, headers=ch).status_code == 404
    requested = http.post(friend_url, headers=ah)
    assert requested.status_code == 200, requested.text
    thread = requested.json()['id']
    assert http.post(friend_url, headers=ah).json()['id'] == thread
    respond = f'/api/collectors/friends/{thread}/respond'
    messages = f'/api/collectors/messages/{thread}'
    assert http.get(messages, headers=ah).status_code == 404
    assert http.post(respond, headers=ah, json={'accept': True}).status_code == 404
    assert http.post(respond, headers=ch, json={'accept': True}).status_code == 404
    assert http.get('/api/collectors/friends', headers=bh).json()[0]['state'] == 'received'
    assert http.post(respond, headers=bh, json={'accept': True}).status_code == 200
    assert http.post('/api/nearby/stop', headers=ah, json={'lease': lease}).status_code == 200
    assert http.get('/api/nearby/collectors', headers=ah).json() == []
    assert http.get(diary_url, headers=ah).json()['state'] == 'accepted'
    payload = {'id': str(uuid4()), 'text': '이 디무 어디에서 구했어요?', 'goods_slot': 0, 'publication': diary['revision']}
    assert http.post(messages, headers=ch, json=payload).status_code == 404
    assert http.post(messages, headers=ah, json={**payload, 'publication': str(uuid4())}).status_code == 409
    assert http.post(messages, headers=ah, json=payload).status_code == 200
    assert http.post(messages, headers=ah, json=payload).status_code == 200
    received = http.get(messages, headers=bh).json()['messages']
    assert len(received) == 1
    assert received[0]['goods_title'] == '디무 토이' and received[0]['own'] is False
    assert http.post(messages, headers=bh, json={'id': str(uuid4()), 'text': '팝업이에요.'}).status_code == 200
    assert len(http.get(messages, headers=ah).json()['messages']) == 2
    assert http.post('/api/collectors/publication', headers=bh, json={'page': None}).status_code == 200
    assert http.get(image, headers=ah).status_code == 404
    assert http.get(diary_url, headers=ah).status_code == 404
    assert http.post(respond, headers=ah, json={'accept': False}).status_code == 200
    assert http.get(messages, headers=ah).status_code == 404


def test_chat_rls_and_account_erasure(service):
    http, admin, api, root = service
    alice, a = member(admin, 'alice')
    bob, b = member(admin, 'bob')
    _, c = member(admin, 'other')
    for row in (a, b):
        admin.execute('INSERT INTO collector_profiles(owner,public_id,nickname) VALUES(%s,%s,%s)',
                      (row['owner'], uuid4(), '캐릭터'))
    one, two = sorted((a['owner'], b['owner']))
    thread = uuid4()
    admin.execute('INSERT INTO collector_friendships VALUES(%s,%s,%s,%s,\'accepted\',now())',
                  (thread, one, two, a['owner']))
    message_id = uuid4()
    admin.execute('INSERT INTO collector_messages VALUES(%s,%s,%s,%s,null,now())',
                  (message_id, thread, a['owner'], '비공개 메시지'))
    admin.commit()
    with psycopg.connect(api) as restricted:
        restricted.execute("SELECT set_config('goodmorning.owner',%s,true)", (c['owner'],))
        assert restricted.execute('SELECT count(*) FROM collector_messages').fetchone() == (0,)
        assert restricted.execute('SELECT count(*) FROM collector_friendships').fetchone() == (0,)
        with pytest.raises(psycopg.errors.InsufficientPrivilege), restricted.transaction():
            restricted.execute('INSERT INTO collector_messages VALUES(%s,%s,%s,%s,null,now())',
                               (uuid4(), thread, c['owner'], '불가'))
    admin.execute('UPDATE account_profiles SET deleting=true WHERE owner=%s', (b['owner'],))
    admin.commit()
    assert http.get(f'/api/collectors/messages/{thread}', headers=headers(alice)).status_code == 404
    admin.execute('DELETE FROM account_sessions WHERE user_id=%s', (b['user_id'],))
    admin.execute('DELETE FROM account_profiles WHERE user_id=%s', (b['user_id'],))
    assert admin.execute('SELECT count(*) AS total FROM collector_messages').fetchone()['total'] == 0
    assert admin.execute('SELECT count(*) AS total FROM collector_friendships').fetchone()['total'] == 0
    admin.commit()



def test_relink_keeps_sticker_and_is_owner_scoped(service):
    http, admin, _, root = service
    alice, a = member(admin, 'alice')
    bob, _ = member(admin, 'bob')
    original = store_page(admin, root, a['owner'])
    asset_path = root / 'assets' / original / 'sticker.png'
    original_bytes = asset_path.read_bytes()
    link = f'/api/goods/assets/{original}/product'
    body = {'goods_manual_title': '새 상품', 'goods_manual_url': 'https://www.amiami.com/eng/detail/?gcode=FIGURE-12345'}
    assert http.put(link, headers=headers(bob), json=body).status_code == 404
    updated = http.put(link, headers=headers(alice), json=body)
    assert updated.status_code == 200, updated.text
    assert updated.json()['metadata']['goods']['title'] == '새 상품'
    assert asset_path.read_bytes() == original_bytes
    assert admin.execute('SELECT snapshot FROM asset_product_links WHERE asset_id=%s',
                         (original,)).fetchone()['snapshot']['title'] == '새 상품'
    assert http.put(link, headers=headers(alice), json={**body, 'goods_manual_url': 'javascript:alert(1)'}).status_code == 422
    assert admin.execute('SELECT snapshot FROM asset_product_links WHERE asset_id=%s',
                         (original,)).fetchone()['snapshot']['title'] == '새 상품'


def test_additive_schema_keeps_existing_diary(secured):
    from server import db_security
    admin, _ = secured
    # A disposable DB shaped like the pre-collector release.
    names = psycopg.sql.SQL(',').join(map(psycopg.sql.Identifier, db_security.COLLECTOR_TABLES))
    admin.execute(psycopg.sql.SQL('DROP TABLE {}').format(names))
    admin.execute("DELETE FROM schema_migrations WHERE version='20261203_collectors_v1'")
    body = {'items': [], 'diaryLayout': [], 'preserve': 'old notebook'}
    admin.execute("INSERT INTO notebook_pages VALUES('old-guest','page:2',%s,now())", (db.Jsonb(body),))
    admin.commit()
    db_security.provision(admin, {service: uuid4().hex for service in db.ROLES})
    assert admin.execute("SELECT body FROM notebook_pages WHERE owner='old-guest'").fetchone()['body'] == body
    assert admin.execute('SELECT count(*) AS n FROM collector_profiles').fetchone()['n'] == 0
    admin.commit()
