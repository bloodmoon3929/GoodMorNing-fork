"""Local GTIN lookup. User-confirmed links stay in owner-scoped asset snapshots."""
import json
import re
from functools import lru_cache
from pathlib import Path
from urllib.parse import quote

from .config import product_url


def normalize(value):
    digits = value.strip()
    if not re.fullmatch(r'[0-9]{8}|[0-9]{12,14}', digits):
        raise ValueError('바코드 숫자 8자리 또는 12~14자리를 확인해 주세요.')
    digits = digits.zfill(14)
    total = sum(int(digit) * (3 if index % 2 == 0 else 1)
                for index, digit in enumerate(reversed(digits[:-1])))
    if not int(digits) or (total + int(digits[-1])) % 10:
        raise ValueError('바코드 확인 숫자가 맞지 않아요. 다시 읽거나 입력해 주세요.')
    return digits


@lru_cache(maxsize=1)
def seed_products():
    rows = json.loads(Path(__file__).with_name('barcode_products.json').read_text(encoding='utf-8'))
    return {
        normalize(row['code']): {
            'title': row['title'], 'url': product_url(row['url']), 'source': row['source'],
        }
        for row in rows
    }


def lookup(con, owner, code):
    aliases = [code[-length:] for length in (8, 12, 13, 14)
               if not code[:-length].strip('0')]
    personal = con.execute("""
        SELECT l.snapshot FROM asset_product_links l
        WHERE l.owner=%s AND l.snapshot->>'barcode'=%s
          AND NOT EXISTS (SELECT 1 FROM asset_trash t
                          WHERE t.asset_id=l.asset_id AND t.owner=l.owner)
        ORDER BY l.confirmed_at DESC, l.asset_id DESC LIMIT 1
    """, (owner, code)).fetchone()
    if personal:
        return 'personal', {**personal['snapshot'], 'source': '내가 연결한 굿즈'}

    row = con.execute("""
        SELECT v.id AS variant_id, o.id AS offer_id, p.name AS title,
               coalesce(nullif(v.attrs->>'management_url',''),o.url,'') AS url,
               coalesce(m.name,'굿모닝 상품 DB') AS source,
               o.affiliate, o.price
        FROM catalog_variants v
        JOIN catalog_products p ON p.id=v.product_id AND p.state='verified'
        LEFT JOIN catalog_offers o ON o.variant_id=v.id
        LEFT JOIN catalog_malls m ON m.id=o.mall_id
        WHERE v.barcode = ANY(%s)
        ORDER BY o.observed_at DESC, o.id LIMIT 1
    """, (aliases,)).fetchone()
    if row:
        if not row['url']:
            row['url'] = 'https://search.shopping.naver.com/search/all?query=' + quote(row['title'])
        return 'catalog', row
    seed = seed_products().get(code)
    if seed:
        return 'seed', seed
