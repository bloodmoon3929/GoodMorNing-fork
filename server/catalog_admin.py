"""Typed catalog management; no raw SQL, accounts, files or credentials in responses."""
from datetime import datetime
from typing import Literal
from uuid import uuid4

from fastapi import HTTPException, Request
from pydantic import BaseModel, ConfigDict, Field, field_validator
from psycopg.types.json import Jsonb

from . import catalog_admin_db as database
from .catalog_access import CatalogAccess
from .goods.barcode import normalize
from .goods.config import product_url

ROOT = '/api/admin/catalog'


class Input(BaseModel):
    model_config = ConfigDict(extra='forbid', str_strip_whitespace=True)


class Filter(Input):
    query: str = Field(default='', max_length=120)
    include_retired: bool = False
    offset: int = Field(default=0, ge=0, le=100000)


class Product(Input):
    variant_id: str = Field(default='', max_length=100)
    version: datetime | None = None
    name: str = Field(min_length=1, max_length=300)
    maker: str = Field(default='', max_length=120)
    description: str = Field(default='', max_length=2000)
    barcode: str = Field(min_length=8, max_length=14)
    url: str = Field(default='', max_length=2048)
    state: Literal['unverified', 'verified'] = 'unverified'

    @field_validator('barcode')
    @classmethod
    def code(cls, value):
        return normalize(value)

    @field_validator('url')
    @classmethod
    def link(cls, value):
        return product_url(value) if value else ''


class Retire(Input):
    variant_id: str = Field(min_length=1, max_length=100)
    version: datetime
    confirm_name: str = Field(min_length=1, max_length=300)


SELECT = '''SELECT p.id AS product_id,v.id AS variant_id,p.name,p.maker,p.description,
    p.state,v.barcode,coalesce(v.attrs->>'management_url','') AS url,p.updated_at AS version,
    (SELECT count(*) FROM catalog_variants all_v WHERE all_v.product_id=p.id) AS variants
    FROM catalog_products p JOIN catalog_variants v ON v.product_id=p.id'''


def listing(con, body):
    query = '%' + body.query.replace('\\', '\\\\').replace('%', '\\%').replace('_', '\\_') + '%'
    rows = con.execute(SELECT + ''' WHERE (%s OR p.state<>'retired')
        AND (p.name ILIKE %s OR p.maker ILIKE %s OR v.barcode ILIKE %s)
        ORDER BY p.updated_at DESC,v.id LIMIT 51 OFFSET %s''',
        (body.include_retired, query, query, query, body.offset)).fetchall()
    return {'items': rows[:50], 'more': len(rows) > 50}


def existing(con, ident, version):
    row = con.execute(SELECT + ' WHERE v.id=%s FOR UPDATE OF p,v', (ident,)).fetchone()
    if not row:
        raise HTTPException(404, '상품을 찾을 수 없어요.')
    if not version or row['version'] != version:
        raise HTTPException(409, '다른 곳에서 수정되었어요. 목록을 새로 불러온 뒤 다시 수정해 주세요.')
    return row


def audit(con, product, action, before, after):
    # Product fields only. No account identifiers, tokens or provider details.
    def clean(row):
        return {k: v for k, v in row.items() if k in ('name','maker','description','barcode','url','state')} if row else None
    con.execute('INSERT INTO catalog_admin_audit(id,product_id,action,before_data,after_data) VALUES(%s,%s,%s,%s,%s)',
                (uuid4(), product, action, Jsonb(clean(before)), Jsonb(clean(after))))


def save(con, body):
    # Serializes writes and equivalent padded GTIN checks without a destructive migration.
    con.execute("SELECT pg_advisory_xact_lock(hashtextextended('goodmorning:catalog-management',0))")
    before = existing(con, body.variant_id, body.version) if body.variant_id else None
    if not before and body.version is not None:
        raise HTTPException(422, '신규 상품에는 이전 버전을 지정할 수 없어요.')
    duplicate = con.execute("SELECT 1 FROM catalog_variants WHERE lpad(barcode,14,'0')=%s AND id<>%s", (body.barcode, body.variant_id)).fetchone()
    if duplicate:
        raise HTTPException(409, '이미 등록된 바코드예요. 삭제된 상품도 검색해 확인해 주세요.')
    product = before['product_id'] if before else 'managed-' + uuid4().hex
    variant = body.variant_id or 'managed-' + uuid4().hex
    if before:
        con.execute('UPDATE catalog_products SET name=%s,maker=%s,description=%s,state=%s,updated_at=clock_timestamp() WHERE id=%s',
                    (body.name, body.maker, body.description, body.state, product))
        con.execute("UPDATE catalog_variants SET barcode=%s,attrs=attrs || %s WHERE id=%s",
                    (body.barcode, Jsonb({'management_url': body.url}), variant))
    else:
        con.execute('INSERT INTO catalog_products(id,name,maker,description,state,created_at,updated_at) VALUES(%s,%s,%s,%s,%s,now(),clock_timestamp())',
                    (product, body.name, body.maker, body.description, body.state))
        con.execute("INSERT INTO catalog_variants(id,product_id,name,barcode,attrs,created_at) VALUES(%s,%s,'기본',%s,%s,now())",
                    (variant, product, body.barcode, Jsonb({'management_url': body.url})))
    after = con.execute(SELECT + ' WHERE v.id=%s', (variant,)).fetchone()
    audit(con, product, 'update' if before else 'create', before, after)
    return after


def retire(con, body):
    before = existing(con, body.variant_id, body.version)
    if body.confirm_name != before['name']:
        raise HTTPException(422, '삭제할 상품명을 정확히 입력해 주세요.')
    con.execute("UPDATE catalog_products SET state='retired',updated_at=clock_timestamp() WHERE id=%s", (before['product_id'],))
    after = {**before, 'state': 'retired'}
    audit(con, before['product_id'], 'retire', before, after)
    return {'retired': True}


def register(app, allowed_origins, local_only, access=None):
    access = access or CatalogAccess()

    def member(request):
        value = getattr(request.state, 'member', None)
        if not value:
            raise HTTPException(403, '소셜 로그인 후 상품 관리를 이용해 주세요.')
        return value

    def origin(request):
        if request.headers.get('origin') not in allowed_origins:
            raise HTTPException(403, '등록된 굿모닝 웹에서 요청해 주세요.')

    def manager(request):
        origin(request)
        user = member(request)
        if not access.allowed(user['user_id']):
            raise HTTPException(403, '이 계정에는 상품 관리 권한이 없어요.')
        return user

    @app.post(ROOT + '/access')
    def status(request: Request):
        origin(request)
        user = member(request)
        return {'allowed': access.allowed(user['user_id'])}

    @app.post(ROOT + '/enroll')
    def enroll(request: Request):
        origin(request)
        return access.request(member(request)['user_id'])

    class Grant(Input):
        code: str = Field(pattern=r'^[A-Fa-f0-9]{8}$')

    @app.post('/api/admin/catalog-enrollment/approve')
    def approve(body: Grant, request: Request):
        local_only(request)
        access.approve(body.code.upper())
        return {'approved': True}

    @app.post('/api/admin/catalog-enrollment/revoke-all')
    def revoke(request: Request):
        local_only(request)
        access.revoke_all()
        return {'revoked': True}

    @app.post(ROOT + '/list')
    def products(body: Filter, request: Request):
        manager(request)
        with database.connection() as con:
            return listing(con, body)

    @app.post(ROOT + '/save')
    def write(body: Product, request: Request):
        manager(request)
        with database.connection() as con:
            result = save(con, body)
            manager(request)  # Revocation during a transaction rolls it back.
        return result

    @app.post(ROOT + '/retire')
    def remove(body: Retire, request: Request):
        manager(request)
        with database.connection() as con:
            result = retire(con, body)
            manager(request)
        return result
