"""Persist the original prototype's pages and binary attachments per owner."""
import hashlib
import io
import json
import re
import struct
from uuid import uuid4
from fastapi import Request, UploadFile, File, HTTPException
from fastapi.responses import FileResponse
from .diary_store import ensure_user, store_page

BOOK_ID = r'[0-9a-f]{32}'
PAGE_NO = r'[1-9][0-9]{0,3}'
DIARY_PAGE = rf'(?:story:chiikawa|page:{PAGE_NO}|book:{BOOK_ID}:page:{PAGE_NO})'
COVER = rf'(?:diary-cover|book:{BOOK_ID}:cover)'
DEFAULT_BOOK_TITLE = '나의 수집 다이어리'


def initialize(con, data):
    # Tables are created from backend/db/legacy/schema.sql.
    (data / 'notebook-files').mkdir(exist_ok=True)


def register(app, data, connection, accessible, normalized_image, now):
    def valid_key(key):
        if not re.fullmatch(rf'(?:home-note|{DIARY_PAGE}|{COVER})', key):
            raise HTTPException(422, '다이어리 페이지 주소를 확인해 주세요.')

    def book_pages(con, owner, book):
        if not book:
            return rf'^(story:chiikawa|page:{PAGE_NO})$'
        if not re.fullmatch(BOOK_ID, book):
            raise HTTPException(422, '다이어리 주소를 확인해 주세요.')
        if not con.execute("SELECT 1 FROM notebook_pages WHERE owner=%s AND page_key=%s",
                           (owner, f'book:{book}:cover')).fetchone():
            raise HTTPException(404, '다이어리를 찾지 못했어요.')
        return rf'^book:{book}:page:{PAGE_NO}$'

    @app.get('/api/notebook/books')
    def books(request: Request):
        with connection() as con:
            rows = con.execute("""SELECT page_key,body->>'title' AS title FROM notebook_pages
                WHERE owner=%s AND page_key ~ %s ORDER BY updated""",
                (request.state.owner, rf'^{COVER}$')).fetchall()
        titles = {row['page_key']: row['title'] for row in rows}
        return [{'id': '', 'title': titles.pop('diary-cover', None) or DEFAULT_BOOK_TITLE},
                *[{'id': key.split(':')[1], 'title': title or DEFAULT_BOOK_TITLE}
                  for key, title in titles.items()]]

    @app.post('/api/notebook/books', status_code=201)
    async def create_book(request: Request):
        try:
            body = await request.json()
            name = body.get('title', '').strip()
            if not 1 <= len(name) <= 24:
                raise ValueError()
        except (ValueError, AttributeError):
            raise HTTPException(422, '다이어리 이름을 24자 이내로 입력해 주세요.') from None
        owner = request.state.owner
        with connection() as con:
            con.execute('SELECT pg_advisory_xact_lock(hashtextextended(%s,0))',
                        (f'notebook-books:{owner}',))
            count = con.execute("""SELECT count(*) AS count FROM notebook_pages
                WHERE owner=%s AND page_key ~ %s""", (owner, rf'^book:{BOOK_ID}:cover$')).fetchone()
            if count['count'] >= 24:
                raise HTTPException(409, '다이어리는 25권까지 만들 수 있어요.')
            book = uuid4().hex
            store_page(con, owner, f'book:{book}:cover', {'title': name, 'items': [], 'diaryLayout': []}, now())
        return {'id': book, 'title': name}

    @app.get('/api/notebook/pages')
    def pages(request: Request, book: str = ''):
        owner = request.state.owner
        with connection() as con:
            pattern = book_pages(con, owner, book)
            return [row['page_key'] for row in con.execute(
                "SELECT page_key FROM notebook_pages WHERE owner=%s AND page_key ~ %s", (owner, pattern))]

    @app.post('/api/notebook/pages', status_code=201)
    def append_page(request: Request, book: str = ''):
        owner = request.state.owner
        with connection() as con:
            pattern = book_pages(con, owner, book)
            # Serialize page number allocation with other appends for this diary.
            con.execute('SELECT pg_advisory_xact_lock(hashtextextended(%s,0))',
                        (f'notebook-append:{owner}:{book}',))
            row = con.execute("""SELECT COALESCE(MAX(substring(page_key FROM '[0-9]+$')::int),1) AS last
                FROM notebook_pages WHERE owner=%s AND page_key ~ %s""",
                (owner, pattern)).fetchone()
            if row['last'] == 9999:
                raise HTTPException(409, '다이어리 장을 더 추가할 수 없어요.')
            prefix = f'book:{book}:' if book else ''
            key = f"{prefix}page:{row['last'] + 1}"
            store_page(con, owner, key, {'items': [], 'diaryLayout': []}, now())
        return {'key': key}

    @app.get('/api/notebook/pages/{key}')
    def read_page(key: str, request: Request):
        valid_key(key)
        with connection() as con:
            row = con.execute('SELECT body FROM notebook_pages WHERE owner=%s AND page_key=%s',
                              (request.state.owner, key)).fetchone()
        return row['body'] if row else None

    @app.put('/api/notebook/pages/{key}')
    async def save_page(key: str, request: Request):
        valid_key(key)
        chunks = bytearray()
        async for chunk in request.stream():
            chunks.extend(chunk)
            if len(chunks) > 512 * 1024:
                raise HTTPException(413, '페이지 내용이 너무 커요. 사진은 별도 첨부로 저장해 주세요.')
        try:
            body = json.loads(chunks)
        except (ValueError, UnicodeDecodeError):
            raise HTTPException(422, '페이지 형식을 확인해 주세요.')
        if not isinstance(body, dict) or not isinstance(body.get('items'), list) or len(body['items']) > 60:
            raise HTTPException(422, '페이지에는 에셋을 60개까지 저장할 수 있어요.')
        if not isinstance(body.get('diaryLayout'), list) or len(body['diaryLayout']) > 100:
            raise HTTPException(422, '사진 배치를 확인해 주세요.')
        if re.fullmatch(COVER, key):
            title = body.get('title')
            if not isinstance(title, str) or len(title) > 24 or body['items'] or body['diaryLayout'] or body.get('photo') is not None:
                raise HTTPException(422, '다이어리 표지 이름을 확인해 주세요.')
        if key == 'home-note':
            style = body.get('cabinetStyle', {})
            if (not isinstance(style, dict) or not isinstance(style.get('name', ''), str)
                    or len(style.get('name', '')) > 24
                    or style.get('color', 'mint') not in ('mint', 'rose', 'sky', 'cream')
                    or style.get('size', 'large') not in ('compact', 'large', 'wide')):
                raise HTTPException(422, '사물함 이름·색상·크기를 확인해 주세요.')
            if body.get('photo') is not None:
                raise HTTPException(422, '사물함에는 스티커와 폴라로이드만 붙일 수 있어요.')
            if any(not isinstance(item, dict) for item in body['items'] + body['diaryLayout']):
                raise HTTPException(422, '스티커·폴라로이드 배치를 확인해 주세요.')
            body['items'] = [{**item, 'finish': 'sticker'} for item in body['items']]
        with connection() as con:
            if key.startswith('book:'):
                book_pages(con, request.state.owner, key.split(':')[1])
            def validate(value, depth=0):
                if depth > 20:
                    raise HTTPException(422, '페이지 구조가 너무 복잡해요.')
                if isinstance(value, dict):
                    if '__gmFile' in value:
                        row = con.execute('SELECT id FROM notebook_files WHERE id=%s AND owner=%s',
                                          (str(value['__gmFile']), request.state.owner)).fetchone()
                        if not row:
                            raise HTTPException(404, '첨부 사진을 찾지 못했어요.')
                    if '__gmAsset' in value:
                        ident = str(value['__gmAsset'])
                        row = con.execute('SELECT id FROM assets WHERE id=%s', (ident,)).fetchone()
                        if not row or not accessible(con, 'asset', ident, request.state.owner):
                            raise HTTPException(404, '스티커를 찾지 못했어요.')
                        if value.get('part') not in ('model', 'thumbnail'):
                            raise HTTPException(422, '에셋 파일 종류를 확인해 주세요.')
                    for child in value.values():
                        validate(child, depth + 1)
                elif isinstance(value, list):
                    for child in value:
                        validate(child, depth + 1)
            validate(body)
            store_page(con, request.state.owner, key, body, now())
        return {'saved': True}

    @app.post('/api/notebook/files', status_code=201)
    async def upload_file(request: Request, attachment: UploadFile = File()):
        content = await attachment.read(16 * 1024 * 1024 + 1)
        await attachment.close()
        if len(content) > 16 * 1024 * 1024:
            raise HTTPException(413, '사진 또는 GLB 파일은 16MB 이하로 올려 주세요.')
        if content.startswith(b'glTF'):
            if len(content) < 20 or struct.unpack_from('<II', content, 4) != (2, len(content)):
                raise HTTPException(422, '올바른 GLB 파일이 아니에요.')
            mime, name = 'model/gltf-binary', 'sticker.glb'
        else:
            try:
                image = normalized_image(content)
                output = io.BytesIO()
                image.save(output, format='PNG')
                content = output.getvalue()
            except ValueError as error:
                raise HTTPException(422, str(error))
            mime, name = 'image/png', 'photo.png'
        ident = hashlib.sha256(request.state.owner.encode() + b'\0' + content).hexdigest()
        (data / 'notebook-files' / ident).write_bytes(content)
        with connection() as con:
            ensure_user(con, request.state.owner)
            con.execute('INSERT INTO notebook_files VALUES(%s,%s,%s,%s) ON CONFLICT DO NOTHING',
                        (ident, request.state.owner, name, mime))
        return {'__gmFile': ident, 'name': name, 'type': mime}

    @app.get('/api/notebook/files/{ident}')
    def get_file(ident: str, request: Request):
        if not re.fullmatch(r'[a-f0-9]{64}', ident):
            raise HTTPException(404)
        with connection() as con:
            row = con.execute('SELECT * FROM notebook_files WHERE id=%s AND owner=%s',
                              (ident, request.state.owner)).fetchone()
        if not row:
            raise HTTPException(404)
        return FileResponse(data / 'notebook-files' / ident, media_type=row['mime'])
