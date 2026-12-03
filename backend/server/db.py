"""Least-privilege database access of the isolated search service (v2 database).

The Rust API owns the schema (backend/db/migrations, `goodmorning-api migrate`)
and backend/db/grants.sql gives this role read access to products and write
access to the public listing tables only. Nothing here runs DDL.
"""
import os
import threading
from contextlib import contextmanager
from pathlib import Path

from psycopg import connect
from psycopg.conninfo import make_conninfo
from psycopg.rows import dict_row
from psycopg.types.json import Jsonb  # noqa: F401  (re-exported for goods.catalog)
from psycopg_pool import ConnectionPool
from pgvector.psycopg import register_vector

ROOT = Path(__file__).resolve().parents[2]  # repository root
ROLE = 'goodmorning_search'
KEY_FILE = 'postgres-search.key'
DATABASE = 'goodmorning_v2'
REQUIRED_TABLE = 'public.catalog_offers'
_pool = None
_lock = threading.Lock()


def data_dir():
    return Path(os.getenv('GOODMORNING_DATA', str(ROOT/'data'))).resolve()


def url():
    """GOODMORNING_SEARCH_DATABASE_URL, else the local v2 database with the search role's key file."""
    explicit = os.getenv('GOODMORNING_SEARCH_DATABASE_URL')
    if explicit:
        return explicit
    key = data_dir()/KEY_FILE
    if not key.is_file():
        raise RuntimeError('검색 DB 설정이 필요합니다. backend/scripts/switch-to-rust.ps1 또는 setup-postgres.ps1을 실행해 주세요.')
    return make_conninfo(host=os.getenv('GOODMORNING_DATABASE_HOST', '127.0.0.1'),
                         port=os.getenv('GOODMORNING_DATABASE_PORT', '55432'),
                         dbname=os.getenv('GOODMORNING_DATABASE_NAME', DATABASE),
                         user=ROLE, password=key.read_text(encoding='utf-8').strip())


def initialize():
    """Fail closed on privileged credentials or a database without the search tables."""
    with connect(url(), row_factory=dict_row) as con:
        _configure(con)
        if not con.execute('SELECT to_regclass(%s) AS found', (REQUIRED_TABLE,)).fetchone()['found']:
            raise RuntimeError('v2 DB 마이그레이션(goodmorning-api migrate)을 먼저 적용해 주세요.')


def _configure(con):
    validate_role(con)
    register_vector(con)
    con.commit()


def validate_role(con):
    with con.cursor(row_factory=dict_row) as cursor:
        role = cursor.execute('SELECT current_user AS name,rolsuper,rolcreatedb,rolcreaterole,rolbypassrls '
                              'FROM pg_roles WHERE rolname=current_user').fetchone()
    if role['name'] != ROLE or any(role[k] for k in ('rolsuper', 'rolcreatedb', 'rolcreaterole', 'rolbypassrls')):
        raise RuntimeError('Privileged or mismatched runtime DB credentials are not allowed.')
    if con.execute("SELECT 1 FROM pg_class WHERE relnamespace='public'::regnamespace "
                   "AND relowner=(SELECT oid FROM pg_roles WHERE rolname=current_user) LIMIT 1").fetchone():
        raise RuntimeError('Runtime role must not own database objects.')


def _pool_for_process():
    global _pool
    with _lock:
        if _pool is None:
            _pool = ConnectionPool(url(), min_size=1, max_size=10, open=True, configure=_configure,
                                   kwargs={'row_factory': dict_row}, name='goodmorning-search')
        return _pool


@contextmanager
def connection():
    with _pool_for_process().connection() as con:
        yield con


def close():
    global _pool
    with _lock:
        if _pool is not None:
            _pool.close()
            _pool = None
