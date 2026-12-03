"""Product-only database role. Never use maintenance credentials in HTTP routes."""
import os
import secrets
from contextlib import contextmanager
from pathlib import Path

import psycopg
from psycopg import sql
from psycopg.rows import dict_row
from fastapi import HTTPException
from . import db

ROLE = 'goodmorning_catalog_admin'
VERSION = '20261203_catalog_admin_v1'
SCHEMA = Path(__file__).resolve().parents[2] / 'backend' / 'db' / 'legacy' / 'catalog_admin_schema.sql'


def provision(con, password, role=None):
    role = role or ROLE
    ident = sql.Identifier(role)
    con.execute(SCHEMA.read_text(encoding='utf-8'))
    if not con.execute('SELECT 1 FROM pg_roles WHERE rolname=%s', (role,)).fetchone():
        con.execute(sql.SQL('CREATE ROLE {}').format(ident))
    con.execute(sql.SQL('ALTER ROLE {} WITH LOGIN NOSUPERUSER NOCREATEDB NOCREATEROLE NOREPLICATION NOBYPASSRLS NOINHERIT PASSWORD {}').format(ident, sql.Literal(password)))
    parents = con.execute('SELECT r.rolname FROM pg_auth_members m JOIN pg_roles r ON r.oid=m.roleid JOIN pg_roles u ON u.oid=m.member WHERE u.rolname=%s', (role,)).fetchall()
    for parent in parents:
        con.execute(sql.SQL('REVOKE {} FROM {}').format(sql.Identifier(parent['rolname']), ident))
    con.execute(sql.SQL('REVOKE ALL ON ALL TABLES IN SCHEMA public FROM {}; REVOKE ALL ON ALL SEQUENCES IN SCHEMA public FROM {}; REVOKE ALL ON SCHEMA public FROM {}').format(ident, ident, ident))
    database = sql.Identifier(con.info.dbname)
    con.execute(sql.SQL('REVOKE ALL ON DATABASE {} FROM {}; GRANT CONNECT ON DATABASE {} TO {}; GRANT USAGE ON SCHEMA public TO {}').format(database, ident, database, ident, ident))
    con.execute(sql.SQL('GRANT SELECT,INSERT,UPDATE ON catalog_products,catalog_variants TO {}').format(ident))
    con.execute(sql.SQL('GRANT INSERT ON catalog_admin_audit TO {}').format(ident))
    con.execute(sql.SQL("ALTER ROLE {} SET statement_timeout='5s'; ALTER ROLE {} SET idle_in_transaction_session_timeout='10s'; ALTER ROLE {} SET search_path=pg_catalog,public").format(ident, ident, ident))
    con.execute('INSERT INTO schema_migrations VALUES(%s,now()) ON CONFLICT DO NOTHING', (VERSION,))


def password():
    path = db.data_dir() / 'postgres-catalog-admin.key'
    if not path.exists():
        path.write_text(secrets.token_urlsafe(32), encoding='utf-8')
    return path.read_text(encoding='utf-8').strip()


@contextmanager
def connection():
    try:
        address = os.getenv('GOODMORNING_CATALOG_ADMIN_DATABASE_URL') or db._local_url(ROLE, 'postgres-catalog-admin.key')
        with psycopg.connect(address, row_factory=dict_row, connect_timeout=5) as con:
            row = con.execute('SELECT current_user AS name,rolsuper,rolcreatedb,rolcreaterole,rolbypassrls FROM pg_roles WHERE rolname=current_user').fetchone()
            if row['name'] != ROLE or any(row[k] for k in ('rolsuper','rolcreatedb','rolcreaterole','rolbypassrls')):
                raise RuntimeError('Invalid product role')
            if con.execute("SELECT 1 FROM pg_class WHERE relnamespace='public'::regnamespace AND relowner=(SELECT oid FROM pg_roles WHERE rolname=current_user) LIMIT 1").fetchone():
                raise RuntimeError('Product role owns objects')
            con.execute("SET LOCAL statement_timeout='5s'")
            yield con
    except HTTPException:
        raise
    except psycopg.errors.UniqueViolation:
        raise HTTPException(409, '이미 등록된 바코드예요. 기존 상품을 검색해 주세요.') from None
    except (psycopg.Error, RuntimeError, OSError):
        raise HTTPException(503, '상품 DB 연결 또는 관리 권한 설정을 확인해 주세요.') from None
