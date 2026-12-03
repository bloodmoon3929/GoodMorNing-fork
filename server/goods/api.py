"""Owner-scoped async photo search and explicit product-to-sticker association."""
import base64
import io
import json
import threading
import time
import uuid
import httpx
from fastapi import Request, Response, UploadFile, File, Form, HTTPException
from pydantic import BaseModel, ConfigDict, Field
from ..db import Jsonb, owner_scope
from .config import DATA, GUIDANCE, product_url
from . import barcode, catalog, upcitemdb

DAY = "now() - interval '1 day'"

def initialize(con):
    pass  # Fixed startup recovery runs through gm_recover_jobs(), not broad SQL rights.

def checked_barcode(raw):
    try:
        return barcode.normalize(raw)
    except ValueError as error:
        raise HTTPException(422, str(error)) from error


def external_barcode(digits):
    try:
        key = (DATA/'search-service.key').read_text(encoding='utf-8').strip()
        response = httpx.get(
            'http://127.0.0.1:8788/barcode', params={'code': digits},
            headers={'Authorization': 'Bearer '+key}, timeout=10, trust_env=False,
        )
        response.raise_for_status()
        answer = response.json()
        if isinstance(answer, dict):
            return answer
    except (httpx.HTTPError, OSError, ValueError):
        pass
    return {'state': 'unavailable'}


def stored_barcode_candidate(con, owner, code):
    row = con.execute(f"""
        SELECT id,body FROM goods_searches
        WHERE owner=%s AND state='completed' AND created>={DAY}
          AND body->>'provider'='upcitemdb' AND body->>'barcode'=%s
        ORDER BY created DESC LIMIT 1
    """, (owner, code)).fetchone()
    if row:
        return {'barcode': code, 'item': row['body']['items'][0],
                'confirmation_search_id': row['id'], 'lookup_source': 'upcitemdb_cached'}


def save_barcode_candidate(con, owner, code, title, url, lookup_source, photo=None):
    ident = uuid.uuid4().hex
    pending = {'id': 'upcitemdb-'+code, 'barcode': code, 'title': title,
               'url': url, 'source': 'UPCitemdb'}
    if photo:
        pending['product_image_url'] = photo
    con.execute(f"DELETE FROM goods_searches WHERE owner=%s AND created<{DAY}", (owner,))
    con.execute("INSERT INTO goods_searches VALUES(%s,%s,'completed',%s,now())",
                (ident, owner, Jsonb({'provider': 'upcitemdb', 'barcode': code, 'items': [pending]})))
    return {'barcode': code, 'item': pending, 'confirmation_search_id': ident,
            'lookup_source': lookup_source}


def selection(con,owner,search_id,candidate_id,manual_url,manual_title,goods_barcode=''):
    code = checked_barcode(goods_barcode) if goods_barcode else ''
    if code and (search_id or candidate_id):
        raise HTTPException(422,'바코드 상품과 사진 후보 중 하나를 선택해 주세요.')
    if manual_url:
        try: url=product_url(manual_url)
        except ValueError as error: raise HTTPException(422,str(error))
        if search_id or candidate_id:raise HTTPException(422,'추천 상품과 직접 링크 중 하나를 선택해 주세요.')
        if code and not manual_title.strip():
            raise HTTPException(422,'바코드와 함께 저장할 상품명을 입력해 주세요.')
        return {'title':manual_title.strip() or '직접 연결한 굿즈','url':url,'source':'직접 연결',
                'confirmed_by_user':True,'match_method':'manual','confirmed_at':int(time.time()),
                **({'barcode':code} if code else {})}
    if code:
        match = barcode.lookup(con, owner, code)
        if match is None:
            raise HTTPException(422,'이 바코드에 연결된 상품을 다시 확인해 주세요.')
        _, item = match
        return {**item, 'barcode':code, 'confirmed_by_user':True,
                'match_method':'manual','confirmed_at':int(time.time())}
    if not search_id and not candidate_id:return None
    row=con.execute(f"SELECT * FROM goods_searches WHERE id=%s AND owner=%s AND state='completed' AND created>={DAY}",(search_id,owner)).fetchone()
    if not row:raise HTTPException(422,'검색 결과가 만료됐어요. 다시 검색해 주세요.')
    item=next((p for p in row['body'].get('items',[]) if p['id']==candidate_id),None)
    if not item:raise HTTPException(422,'추천 목록에서 상품을 다시 선택해 주세요.')
    return {**{k:v for k,v in item.items() if k not in ('image_data','similarity')},
            'confirmed_by_user':True,'match_method':'user_selected_recommendation','confirmed_at':int(time.time())}

class ProductLink(BaseModel):
    model_config = ConfigDict(extra='forbid', str_strip_whitespace=True)
    goods_search_id: str = Field(default='', max_length=64)
    goods_candidate_id: str = Field(default='', max_length=100)
    goods_manual_url: str = Field(default='', max_length=2048)
    goods_manual_title: str = Field(default='', max_length=300)
    goods_barcode: str = Field(default='', max_length=14)


def register(app,connection,uploaded_image):
    gate=threading.BoundedSemaphore(2)
    def run(ident,photo,query,owner):
        try:
            key=(DATA/'search-service.key').read_text(encoding='utf-8').strip()
            response=httpx.post('http://127.0.0.1:8788/search',headers={'Authorization':'Bearer '+key},
                json={'photo':photo,'query':query},timeout=300,trust_env=False)
            if response.status_code!=200:
                message=response.json().get('detail','상품을 찾지 못했어요. 다시 시도해 주세요.')
                body={'message':message};state='failed'
            else:body=response.json();state='completed'
        except (httpx.HTTPError,ValueError,OSError):
            body={'message':'상품 검색 서버에 연결하지 못했어요. 잠시 후 다시 시도하거나 링크를 직접 연결해 주세요.'};state='failed'
        finally:gate.release()
        body['guidance']=GUIDANCE
        with owner_scope(owner), connection() as con:
            con.execute('UPDATE goods_searches SET state=%s,body=%s WHERE id=%s',(state,Jsonb(body),ident))

    @app.put('/api/goods/assets/{ident}/product')
    def change_product(ident: str, request: Request, value: ProductLink):
        owner = request.state.owner
        with connection() as con:
            row = con.execute('''SELECT a.metadata FROM assets a JOIN ownership o
                ON o.kind='asset' AND o.ident=a.id WHERE a.id=%s AND o.owner=%s AND a.kind='sticker'
                AND NOT EXISTS(SELECT 1 FROM asset_trash t WHERE t.owner=%s AND t.asset_id=a.id)
                FOR UPDATE OF a''', (ident, owner, owner)).fetchone()
            if not row:
                raise HTTPException(404, '수정할 수 있는 스티커를 찾지 못했어요.')
            linked = selection(con, owner, value.goods_search_id, value.goods_candidate_id,
                               value.goods_manual_url, value.goods_manual_title, value.goods_barcode)
            metadata = row['metadata']
            if linked:
                metadata = {**metadata, 'goods': linked}
            else:
                metadata = {key: val for key, val in metadata.items() if key != 'goods'}
            con.execute('UPDATE assets SET metadata=%s WHERE id=%s', (Jsonb(metadata), ident))
            con.execute('DELETE FROM asset_product_links WHERE asset_id=%s AND owner=%s', (ident, owner))
            catalog.link_asset(con, ident, owner, linked)
        return {'metadata': metadata}

    @app.get('/api/goods/barcodes/{code}')
    def barcode_result(code:str, request:Request, response:Response):
        response.headers['Cache-Control'] = 'no-store'
        digits = code.strip()
        code = checked_barcode(code)
        owner = request.state.owner
        with connection() as con:
            match = barcode.lookup(con, owner, code)
            if match is not None:
                lookup_source, item = match
                return {'barcode': code, 'item': item, 'lookup_source': lookup_source}
            existing = stored_barcode_candidate(con, owner, code)
        if existing is not None:
            return existing

        answer = external_barcode(digits)
        state, item = answer.get('state'), answer.get('item')
        if state == 'found' and isinstance(item, dict) and item.get('barcode') == code:
            title, url = item.get('title'), item.get('url')
            if (isinstance(title, str) and title.strip() and isinstance(url, str)
                    and url.startswith('https://www.upcitemdb.com/upc/')):
                cached = answer.get('cached')
                lookup_source = 'upcitemdb'
                if cached is True:
                    lookup_source = 'upcitemdb_cached'
                elif cached is False:
                    lookup_source = 'upcitemdb_live'
                with connection() as con:
                    return stored_barcode_candidate(con, owner, code) or save_barcode_candidate(
                        con, owner, code, title.strip()[:300], url, lookup_source,
                        photo=upcitemdb.photo_url(item.get('product_image_url')),
                    )
        return {'barcode': code, 'item': None,
                'external_lookup': state if state in ('not_found', 'rate_limited') else 'unavailable'}

    @app.post('/api/goods/searches',status_code=202)
    async def begin(request:Request,photo:UploadFile=File(),query:str=Form('',max_length=80),box:str=Form('[0,0,1,1]')):
        try:
            bounds=json.loads(box)
            if len(bounds)!=4 or any(type(x) not in (int,float) or not 0<=x<=1 for x in bounds) or bounds[2]-bounds[0]<.02 or bounds[3]-bounds[1]<.02:raise ValueError()
        except (ValueError,TypeError):raise HTTPException(422,'사진에서 굿즈 영역을 선택해 주세요.')
        image=await uploaded_image(photo)
        w,h=image.size; image=image.crop((int(bounds[0]*w),int(bounds[1]*h),int(bounds[2]*w),int(bounds[3]*h))).convert('RGB');image.thumbnail((640,640))
        output=io.BytesIO();image.save(output,format='JPEG',quality=90)
        if not gate.acquire(blocking=False):raise HTTPException(429,'검색 중인 사진이 많아요. 잠시 후 다시 시도해 주세요.')
        ident=uuid.uuid4().hex
        try:
            with connection() as con:
                active=con.execute("SELECT id FROM goods_searches WHERE owner=%s AND state='running'",(request.state.owner,)).fetchone()
                if active:raise HTTPException(429,'이전에 올린 사진을 검색 중이에요. 결과를 기다려 주세요.')
                con.execute(f'DELETE FROM goods_searches WHERE created<{DAY}')
                con.execute('INSERT INTO goods_searches VALUES(%s,%s,%s,%s,now())',(ident,request.state.owner,'running',Jsonb({})))
            threading.Thread(target=run,args=(ident,base64.b64encode(output.getvalue()).decode(),query.strip(),request.state.owner),daemon=True).start()
        except Exception:gate.release();raise
        return {'id':ident,'state':'running'}

    @app.get('/api/goods/searches/{ident}')
    def result(ident:str,request:Request):
        with connection() as con:row=con.execute('SELECT * FROM goods_searches WHERE id=%s AND owner=%s',(ident,request.state.owner)).fetchone()
        if not row:raise HTTPException(404,'검색 결과를 찾지 못했어요.')
        return {'id':ident,'state':row['state'],**row['body']}
