"""Explicit diary snapshots, mutual radar discovery and private questions."""
import math
import re
from pathlib import Path
from uuid import UUID, uuid4

from fastapi import HTTPException, Request
from fastapi.responses import FileResponse
from pydantic import BaseModel, ConfigDict, Field

from . import account_policy, nearby
from .db import Jsonb, connection
from .notebook import DIARY_PAGE

ASSET = r'[A-Za-z0-9_-]{1,80}'
FILE = r'[0-9a-f]{64}'


class Publication(BaseModel):
    model_config = ConfigDict(extra='forbid')
    page: str | None = Field(default=None, pattern=f'^{DIARY_PAGE}$')


class FriendAction(BaseModel):
    model_config = ConfigDict(extra='forbid')
    accept: bool


class Message(BaseModel):
    model_config = ConfigDict(extra='forbid', str_strip_whitespace=True)
    id: UUID
    text: str = Field(min_length=1, max_length=1000)
    goods_slot: int | None = Field(default=None, ge=0, lt=160)
    publication: UUID | None = None


class GuestNote(BaseModel):
    model_config = ConfigDict(extra='forbid', str_strip_whitespace=True)
    note: str = Field(max_length=300)


def member(request):
    current = getattr(request.state, 'member', None)
    if not current or not current['profile_ready']:
        raise HTTPException(403, '수집가 교류는 프로필 설정을 마친 후 이용할 수 있어요.')
    return current


def profile(con, current):
    return con.execute("""INSERT INTO collector_profiles(owner,public_id,nickname)
        VALUES(%s,%s,%s) ON CONFLICT(owner) DO UPDATE SET nickname=excluded.nickname
        RETURNING owner,public_id,nickname,snapshot""",
        (current['owner'], uuid4(), current['display_name'])).fetchone()


def target(con, ident):
    result = con.execute("""SELECT c.* FROM collector_profiles c JOIN account_profiles p ON p.owner=c.owner
        WHERE c.public_id=%s AND NOT p.deleting AND p.profile_ready
        AND p.terms_version=%s AND p.privacy_version=%s""",
        (ident, account_policy.VERSION, account_policy.VERSION)).fetchone()
    if not result:
        raise HTTPException(404, '수집가를 찾을 수 없어요.')
    return result


def friendship(con, owner, other):
    return con.execute("""SELECT id,status,requested_by,owner_a,owner_b FROM collector_friendships
        WHERE owner_a=least(%s,%s) AND owner_b=greatest(%s,%s)""",
        (owner, other, owner, other)).fetchone()


def may_discover(current, other):
    return other in nearby.registry.visible_owners(current['owner'], current['token_hash'])


def view_snapshot(con, ident, current):
    row = target(con, ident)
    owner = current['owner']
    relation = friendship(con, owner, row['owner']) if owner != row['owner'] else None
    if not row['snapshot'] or not (
        owner == row['owner'] or relation and relation['status'] == 'accepted'
        or may_discover(current, row['owner'])
    ):
        raise HTTPException(404, '현재 볼 수 있는 공개 다이어리가 없어요.')
    return row, relation


def num(item, key, default, lower, upper):
    value = item.get(key)
    if type(value) not in (float, int) or isinstance(value, float) and not math.isfinite(value):
        return default
    return min(upper, max(lower, value))


def snapshot(con, body):
    rows = []
    for kind, source in (('sticker', body.get('items', [])), ('photo', body.get('diaryLayout', []))):
        for item in source:
            if not isinstance(item, dict) or item.get('removed'):
                continue
            ref = item.get('file')
            if kind == 'sticker':
                ref = item.get('preview') or ref
            ref = ref if isinstance(ref, dict) else {}
            asset = str(ref.get('__gmAsset') or item.get('backendAssetId') or '')
            attachment = str(ref.get('__gmFile') or '')
            media = None
            goods = None
            if re.fullmatch(ASSET, asset):
                row = con.execute("""SELECT a.metadata FROM assets a WHERE a.id=%s
                    AND NOT EXISTS(SELECT 1 FROM asset_trash t WHERE t.asset_id=a.id)""",
                    (asset,)).fetchone()
                if row:
                    media = {'asset': asset}
                    linked = row['metadata'].get('goods')
                    value = linked.get('title') if isinstance(linked, dict) else None
                    if isinstance(value, str) and value.strip():
                        goods = value.strip()[:300]
            elif re.fullmatch(FILE, attachment) and con.execute(
                "SELECT 1 FROM notebook_files WHERE id=%s AND mime='image/png'", (attachment,)).fetchone():
                media = {'file': attachment}
            elif kind == 'photo' and item.get('source') in ('theater', 'photozone'):
                media = {'sample': item['source']}
            text = item.get('caption')
            if media:
                rows.append({
                    'kind': kind, 'media': media,
                    'x': num(item, 'x', 15, 0, 100), 'y': num(item, 'y', 20, 0, 100),
                    'size': num(item, 'size', 25, 10, 90), 'rotation': num(item, 'rotation', 0, -180, 180),
                    'caption': text[:70] if isinstance(text, str) else '',
                    'goods_title': goods,
                })
    return {'revision': str(uuid4()), 'rows': rows}


def card(row):
    result = {'id': str(row['public_id']), 'name': row['nickname']}
    title = row.get('title') or (row.get('snapshot') or {}).get('title')
    if title:
        result['title'] = title
    return result


def state(relation, owner):
    if not relation:
        return 'available'
    if relation['status'] in ('accepted', 'closed'):
        return relation['status']
    return 'sent' if relation['requested_by'] == owner else 'received'


def diary_of(row):
    """The published diary's book id ('' for the first diary) and title."""
    shot = row['snapshot'] or {}
    page = shot.get('page') or ''
    book = page.split(':')[1] if page.startswith('book:') else ''
    return book, (shot.get('title') or f"{row['nickname']}의 다이어리")[:24]


def guestbook(con, owner, viewer, diary=None):
    """Notes left in one published diary, or in all of [owner]'s diaries."""
    scope = '' if diary is None else ' AND diary=%s'
    params = (viewer, owner) if diary is None else (viewer, owner, diary)
    rows = con.execute(f"""SELECT visitor_name AS name, note, visitor=%s AS own,
            diary, diary_title FROM collector_guestbook WHERE diary_owner=%s{scope}
            ORDER BY updated_at DESC LIMIT 50""", params).fetchall()
    own = None
    if diary is not None:
        own = con.execute("""SELECT note FROM collector_guestbook
            WHERE diary_owner=%s AND diary=%s AND visitor=%s""", (owner, diary, viewer)).fetchone()
    return {'entries': [{key: value for key, value in dict(row).items() if key != 'diary'}
                        for row in rows],
            'own_note': own['note'] if own else ''}


def register(app, data):
    @app.get('/api/collectors/publication')
    def my_publication(request: Request):
        current = member(request)
        with connection() as con:
            row = con.execute('SELECT snapshot FROM collector_profiles WHERE owner=%s', (current['owner'],)).fetchone()
        return nearby.response({'page': row['snapshot']['page'] if row and row['snapshot'] else None})

    @app.post('/api/collectors/publication')
    def publish_diary(request: Request, value: Publication):
        current = member(request)
        with connection() as con:
            profile(con, current)
            exported = None
            if value.page:
                row = con.execute('SELECT body FROM notebook_pages WHERE owner=%s AND page_key=%s',
                    (current['owner'], value.page)).fetchone()
                if not row:
                    raise HTTPException(404, '편집 화면에서 장을 먼저 게시해 주세요.')
                cover_key = ':'.join(value.page.split(':')[:2]) + ':cover' if value.page.startswith('book:') else 'diary-cover'
                cover = con.execute("SELECT body->>'title' AS title FROM notebook_pages WHERE owner=%s AND page_key=%s",
                                    (current['owner'], cover_key)).fetchone()
                exported = {'page': value.page, **snapshot(con, row['body'])}
                if cover and cover['title']:
                    exported['title'] = cover['title']
                if not exported['rows']:
                    raise HTTPException(422, '공개할 사진이나 스티커가 있는 장을 선택해 주세요.')
            con.execute('UPDATE collector_profiles SET snapshot=%s,updated_at=now() WHERE owner=%s',
                (Jsonb(exported) if exported else None, current['owner']))
        return nearby.response({'page': value.page})

    @app.get('/api/nearby/collectors')
    def visible_collectors(request: Request):
        current = member(request)
        owners = nearby.registry.visible_owners(current['owner'], current['token_hash'])
        if not owners:
            return nearby.response([])
        with connection() as con:
            rows = con.execute("""SELECT c.public_id,c.nickname,c.snapshot->>'title' AS title FROM collector_profiles c JOIN account_profiles p ON p.owner=c.owner
                WHERE c.owner=ANY(%s) AND c.snapshot IS NOT NULL AND NOT p.deleting AND p.profile_ready
                AND p.terms_version=%s AND p.privacy_version=%s ORDER BY c.public_id LIMIT 60""",
                (list(owners), account_policy.VERSION, account_policy.VERSION)).fetchall()
        return nearby.response([card(row) for row in rows])

    @app.get('/api/collectors/guestbook')
    def own_guestbook(request: Request):
        current = member(request)
        with connection() as con:
            return nearby.response(guestbook(con, current['owner'], current['owner']))

    @app.get('/api/collectors/visits')
    def history(request: Request):
        current = member(request)
        with connection() as con:
            rows = con.execute("""SELECT v.public_id, v.diary_name AS nickname, v.visited_at, v.diary_owner,
                    EXISTS(SELECT 1 FROM collector_friendships f WHERE f.status='accepted'
                        AND f.owner_a=least(v.visitor,v.diary_owner)
                        AND f.owner_b=greatest(v.visitor,v.diary_owner)) AS friend,
                    EXISTS(SELECT 1 FROM collector_profiles c JOIN account_profiles a ON a.owner=c.owner
                        WHERE c.owner=v.diary_owner AND c.snapshot IS NOT NULL
                        AND NOT a.deleting AND a.profile_ready
                        AND a.terms_version=%s AND a.privacy_version=%s) AS published
                FROM collector_visits v
                WHERE v.visitor=%s ORDER BY v.visited_at DESC LIMIT 50""",
                (account_policy.VERSION, account_policy.VERSION, current['owner'])).fetchall()
            visible = nearby.registry.visible_owners(current['owner'], current['token_hash'])
            return nearby.response([{**card(row), 'visited_at': row['visited_at'].isoformat(),
                'available': row['published'] and (row['friend'] or row['diary_owner'] in visible)}
                for row in rows])

    @app.get('/api/collectors/diaries/{ident}/guestbook')
    def read_guestbook(request: Request, ident: UUID):
        current = member(request)
        with connection() as con:
            row, _ = view_snapshot(con, ident, current)
            book, _ = diary_of(row)
            return nearby.response(guestbook(con, row['owner'], current['owner'], book))

    @app.post('/api/collectors/diaries/{ident}/guestbook')
    def save_guestbook(request: Request, ident: UUID, value: GuestNote):
        current = member(request)
        with connection() as con:
            row, _ = view_snapshot(con, ident, current)
            visitor, owner = current['owner'], row['owner']
            if visitor == owner:
                raise HTTPException(422, '내 방명록에는 방문 글을 남길 수 없어요.')
            book, title = diary_of(row)
            if value.note:
                profile(con, current)
                con.execute("""INSERT INTO collector_guestbook(diary_owner,diary,diary_title,visitor,visitor_name,note)
                    VALUES(%s,%s,%s,%s,%s,%s) ON CONFLICT(diary_owner,diary,visitor) DO UPDATE SET
                    note=excluded.note,visitor_name=excluded.visitor_name,
                    diary_title=excluded.diary_title,updated_at=now()""",
                    (owner, book, title, visitor, current['display_name'], value.note))
            else:
                con.execute("DELETE FROM collector_guestbook WHERE diary_owner=%s AND diary=%s AND visitor=%s",
                            (owner, book, visitor))
            return nearby.response(guestbook(con, owner, visitor, book))

    @app.get('/api/collectors/diaries/{ident}')
    def public_diary(request: Request, ident: UUID):
        current = member(request)
        with connection() as con:
            row, relation = view_snapshot(con, ident, current)
            if row['owner'] != current['owner']:
                profile(con, current)
                con.execute("""INSERT INTO collector_visits(visitor,diary_owner,public_id,diary_name)
                    VALUES(%s,%s,%s,%s) ON CONFLICT(visitor,diary_owner) DO UPDATE SET
                    diary_name=excluded.diary_name,visited_at=now()""",
                    (current['owner'], row['owner'], row['public_id'], row['nickname']))
        return nearby.response({
            **card(row), 'self': row['owner'] == current['owner'],
            'friendship': str(relation['id']) if relation and relation['status'] != 'closed' else None,
            'state': state(relation, current['owner']),
            'revision': row['snapshot']['revision'],
            'rows': [
                {**{key: val for key, val in item.items() if key != 'media'}, 'slot': slot,
                 'image_path': f"/api/collectors/diaries/{ident}/image/{slot}?revision={row['snapshot']['revision']}"}
                for slot, item in enumerate(row['snapshot']['rows'])
            ],
        })

    @app.get('/api/collectors/diaries/{ident}/image/{slot}')
    def diary_image(request: Request, ident: UUID, slot: int, revision: UUID):
        current = member(request)
        with connection() as con:
            row, _ = view_snapshot(con, ident, current)
        if str(revision) != row['snapshot']['revision'] or not 0 <= slot < len(row['snapshot']['rows']):
            raise HTTPException(404)
        media = row['snapshot']['rows'][slot]['media']
        if 'asset' in media:
            folder = data / 'assets' / media['asset']
            animation = folder / 'photo.gif'
            path = animation if animation.is_file() else folder / 'sticker.png'
        elif 'file' in media:
            path = data / 'notebook-files' / media['file']
        else:
            path = Path(__file__).resolve().parents[2] / 'frontend' / 'assets' / 'samples' / f"{media['sample']}.jpg"
        if not path.is_file():
            raise HTTPException(404)
        mime = {'.gif': 'image/gif', '.jpg': 'image/jpeg'}.get(path.suffix, 'image/png')
        return FileResponse(path, media_type=mime, headers={'Cache-Control': 'private, no-store'})

    @app.post('/api/collectors/friends/{ident}/request')
    def request_friend(request: Request, ident: UUID):
        current = member(request)
        owner = current['owner']
        with connection() as con:
            peer, _ = view_snapshot(con, ident, current)
            other = peer['owner']
            if other == owner:
                raise HTTPException(422, '자신에게 친구 요청을 할 수 없어요.')
            profile(con, current)
            relation = friendship(con, owner, other)
            if relation and relation['status'] == 'closed':
                raise HTTPException(409, '이 수집가에게 다시 요청할 수 없어요.')
            if not relation:
                recent = con.execute("""SELECT count(*) AS count FROM collector_friendships
                    WHERE requested_by=%s AND updated_at>now()-interval '1 day'""", (owner,)).fetchone()['count']
                if recent >= 20:
                    raise HTTPException(429, '오늘 친구 요청 횟수를 모두 사용했어요.')
                con.execute("""INSERT INTO collector_friendships(id,owner_a,owner_b,requested_by,status)
                    VALUES(%s,least(%s,%s),greatest(%s,%s),%s,'pending')
                    ON CONFLICT(owner_a,owner_b) DO NOTHING""",
                    (uuid4(), owner, other, owner, other, owner))
                relation = friendship(con, owner, other)
        return nearby.response({'id': str(relation['id']), 'state': state(relation, owner)})

    @app.get('/api/collectors/friends')
    def friends(request: Request):
        current = member(request)
        owner = current['owner']
        with connection() as con:
            rows = con.execute("""SELECT f.*,c.public_id,c.nickname,c.snapshot IS NOT NULL AS published
                FROM collector_friendships f JOIN collector_profiles c
                    ON c.owner=CASE WHEN f.owner_a=%s THEN f.owner_b ELSE f.owner_a END
                JOIN account_profiles p ON p.owner=c.owner
                WHERE %s IN(f.owner_a,f.owner_b) AND f.status<>'closed' AND NOT p.deleting
                AND p.profile_ready AND p.terms_version=%s AND p.privacy_version=%s
                ORDER BY f.updated_at DESC,f.id""", (owner, owner, account_policy.VERSION, account_policy.VERSION)).fetchall()
        return nearby.response([{**card(row), 'thread': str(row['id']), 'state': state(row, owner),
                                 'published': row['published']} for row in rows])

    @app.post('/api/collectors/friends/{thread}/respond')
    def respond(request: Request, thread: UUID, action: FriendAction):
        current = member(request)
        owner = current['owner']
        with connection() as con:
            row = con.execute("""UPDATE collector_friendships SET status=%s,updated_at=now()
                WHERE id=%s AND %s IN(owner_a,owner_b)
                AND ((status='pending' AND requested_by<>%s) OR (NOT %s AND status<>'closed'))
                RETURNING id""",
                ('accepted' if action.accept else 'closed', thread, owner, owner, action.accept)).fetchone()
            if not row:
                raise HTTPException(404, '처리할 친구 요청을 찾을 수 없어요.')
        return nearby.response({'state': 'accepted' if action.accept else 'closed'})

    def active_thread(con, thread, owner, lock=False):
        row = con.execute("""SELECT f.* FROM collector_friendships f JOIN account_profiles p
            ON p.owner=CASE WHEN f.owner_a=%s THEN f.owner_b ELSE f.owner_a END
            WHERE f.id=%s AND %s IN(f.owner_a,f.owner_b) AND f.status='accepted'
            AND NOT p.deleting AND p.profile_ready AND p.terms_version=%s AND p.privacy_version=%s"""
            + (' FOR UPDATE OF f' if lock else ''),
            (owner, thread, owner, account_policy.VERSION, account_policy.VERSION)).fetchone()
        if not row:
            raise HTTPException(404, '친구와의 대화만 열 수 있어요.')
        return row

    @app.get('/api/collectors/messages/{thread}')
    def messages(request: Request, thread: UUID, before: UUID | None = None):
        owner = member(request)['owner']
        with connection() as con:
            active_thread(con, thread, owner)
            cursor = con.execute("SELECT sent_at,id FROM collector_messages WHERE friendship=%s AND id=%s",
                (thread, before)).fetchone() if before else None
            if before and not cursor:
                raise HTTPException(404, '이전 대화를 찾을 수 없어요.')
            query = """SELECT * FROM collector_messages WHERE friendship=%s"""
            args = [thread]
            if cursor:
                query += ' AND (sent_at,id)<(%s,%s)'
                args.extend((cursor['sent_at'], cursor['id']))
            rows = con.execute(query + ' ORDER BY sent_at DESC,id DESC LIMIT 51', args).fetchall()
        return nearby.response({
            'has_more': len(rows) > 50, 'messages': [
                {'id': str(row['id']), 'own': row['sender'] == owner, 'text': row['message'],
                 'goods_title': row['goods_title'], 'sent_at': row['sent_at'].isoformat()}
                for row in reversed(rows[:50])
            ],
        })

    @app.post('/api/collectors/messages/{thread}')
    def send_message(request: Request, thread: UUID, value: Message):
        owner = member(request)['owner']
        with connection() as con:
            relation = active_thread(con, thread, owner, lock=True)
            existing = con.execute("""SELECT 1 FROM collector_messages WHERE id=%s AND friendship=%s AND sender=%s""",
                (value.id, thread, owner)).fetchone()
            if existing:
                return nearby.response({'sent': True})
            goods = None
            if value.goods_slot is not None:
                other = relation['owner_b'] if relation['owner_a'] == owner else relation['owner_a']
                row = con.execute('SELECT snapshot FROM collector_profiles WHERE owner=%s', (other,)).fetchone()
                source = row['snapshot'] if row else None
                if not source or source['revision'] != str(value.publication) or value.goods_slot >= len(source['rows']):
                    raise HTTPException(409, '공개 장이 바뀌었어요. 다이어리에서 굿즈를 다시 선택해 주세요.')
                goods = source['rows'][value.goods_slot]['goods_title']
                if not goods:
                    raise HTTPException(422, '연결된 상품 정보를 찾지 못했어요.')
            count = con.execute("""SELECT count(*) AS count FROM collector_messages
                WHERE friendship=%s AND sender=%s AND sent_at>now()-interval '1 minute'""",
                (thread, owner)).fetchone()['count']
            if count >= 15:
                raise HTTPException(429, '메시지를 잠시 후 다시 보내 주세요.')
            saved = con.execute("""INSERT INTO collector_messages(id,friendship,sender,message,goods_title)
                VALUES(%s,%s,%s,%s,%s) ON CONFLICT(id) DO NOTHING RETURNING id""",
                (value.id, thread, owner, value.text, goods)).fetchone()
            if not saved:
                raise HTTPException(409, '메시지를 다시 작성해 주세요.')
        return nearby.response({'sent': True})
