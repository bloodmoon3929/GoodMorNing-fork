"""Public, fixed projection of the goods catalog for the presentation."""
from fastapi import HTTPException, Response
from psycopg import Error
from psycopg_pool import PoolTimeout

from .goods.barcode import seed_products

CATALOG_PATH = '/api/presentation/catalog'
PUBLIC_PATHS = frozenset(('/db', '/db/', '/db/index.html', CATALOG_PATH))


def register(app, connection):
    @app.get(CATALOG_PATH)
    def catalog(response: Response):
        try:
            with connection() as con:
                con.execute('SET TRANSACTION READ ONLY')
                con.execute("SET LOCAL statement_timeout='2s'")
                rows = con.execute("""
                    SELECT left(p.name, 300) AS title, v.barcode, count(*) OVER () AS total
                    FROM catalog_variants v
                    JOIN catalog_products p ON p.id = v.product_id
                    WHERE p.state = 'verified'
                      AND v.barcode ~ '^([0-9]{8}|[0-9]{12,14})$'
                    ORDER BY title, v.barcode
                    LIMIT 100
                """).fetchall()
        except (Error, PoolTimeout) as error:
            raise HTTPException(503, '상품 DB에 연결할 수 없어요.') from error

        response.headers['Cache-Control'] = 'no-store'
        return {
            'verified_total': rows[0]['total'] if rows else 0,
            'verified': [{'title': row['title'], 'barcode': row['barcode']} for row in rows],
            'seed': [{'title': product['title'], 'barcode': code}
                     for code, product in seed_products().items()],
        }
