"""The v2 database in the goodmorning-postgres container (Windows server PC).

  prepare   create database goodmorning_v2, the roles goodmorning_v2_api (Rust API
            and AI worker) and goodmorning_search (isolated search), pgvector
  grant     apply backend/db/grants.sql (run after every `goodmorning-api migrate`)
  backup    pg_dump -Fc into data/backups and verify it with pg_restore --list
  export-studies    export consented evaluation sessions into data/study-exports

Passwords live in ignored data/*.key files and are never printed.
"""
import argparse
from datetime import datetime, timezone
import json
import os
from pathlib import Path
import secrets
import shutil
import subprocess
import sys
import tempfile

import psycopg
from psycopg import sql

ROOT = Path(__file__).resolve().parents[2]
DATA = Path(os.getenv('GOODMORNING_DATA', str(ROOT / 'data'))).resolve()
CONTAINER = 'goodmorning-postgres'
ADMIN = 'goodmorning'
V2_DATABASE = 'goodmorning_v2'
LEGACY_DATABASE = 'goodmorning'
ROLES = {'goodmorning_v2_api': 'postgres-v2-api.key', 'goodmorning_search': 'postgres-search.key'}
MARKERS = {V2_DATABASE: 'diary_pages', LEGACY_DATABASE: 'notebook_pages'}


def read_key(name, create=False):
    path = DATA / name
    if not path.is_file():
        if not create:
            raise RuntimeError('Missing key file')
        DATA.mkdir(parents=True, exist_ok=True)
        path.write_text(secrets.token_urlsafe(32), encoding='utf-8')
    return path.read_text(encoding='utf-8').strip()


def admin_connection(database):
    return psycopg.connect(host=os.getenv('GOODMORNING_DATABASE_HOST', '127.0.0.1'),
                           port=os.getenv('GOODMORNING_DATABASE_PORT', '55432'), dbname=database,
                           user=ADMIN, password=read_key('postgres.key'), autocommit=True, connect_timeout=10)


def prepare_role(con, role, key_name):
    password = read_key(key_name, create=True)
    if not con.execute('SELECT 1 FROM pg_roles WHERE rolname=%s', (role,)).fetchone():
        con.execute(sql.SQL('CREATE ROLE {}').format(sql.Identifier(role)))
    ident = sql.Identifier(role)
    con.execute(sql.SQL('ALTER ROLE {} WITH LOGIN NOSUPERUSER NOCREATEDB NOCREATEROLE NOREPLICATION NOBYPASSRLS '
                        'NOINHERIT PASSWORD {}').format(ident, sql.Literal(password)))
    con.execute(sql.SQL("ALTER ROLE {} SET statement_timeout='30s'").format(ident))
    con.execute(sql.SQL("ALTER ROLE {} SET idle_in_transaction_session_timeout='60s'").format(ident))
    con.execute(sql.SQL('ALTER ROLE {} SET search_path=pg_catalog,public').format(ident))


def prepare():
    with admin_connection(LEGACY_DATABASE) as con:
        if not con.execute('SELECT 1 FROM pg_database WHERE datname=%s', (V2_DATABASE,)).fetchone():
            con.execute(sql.SQL('CREATE DATABASE {} OWNER {}').format(sql.Identifier(V2_DATABASE), sql.Identifier(ADMIN)))
        for role, key_name in ROLES.items():
            prepare_role(con, role, key_name)
    with admin_connection(V2_DATABASE) as con:
        con.execute('CREATE EXTENSION IF NOT EXISTS vector')
    print('v2 database and runtime roles ready (passwords stay in data/*.key).')


def grant():
    with admin_connection(V2_DATABASE) as con:
        con.execute((ROOT / 'backend' / 'db' / 'grants.sql').read_text(encoding='utf-8'))
    print('v2 runtime privileges applied.')


def docker():
    found = shutil.which('docker')
    if found:
        return found
    for base in (Path(os.environ.get('LOCALAPPDATA', '')) / 'Programs/DockerDesktop',
                 Path(os.environ.get('ProgramFiles', '')) / 'Docker/Docker'):
        candidate = base / 'resources/bin/docker.exe'
        if candidate.is_file():
            return str(candidate)
    raise RuntimeError('Docker CLI was not found.')


def backup(database):
    folder = DATA / 'backups'
    folder.mkdir(parents=True, exist_ok=True)
    stamp = datetime.now(timezone.utc).strftime('%Y%m%dT%H%M%SZ')
    path = folder / f'{database}-{stamp}.dump'
    with path.open('wb') as output:
        result = subprocess.run([docker(), 'exec', CONTAINER, 'pg_dump', '-U', ADMIN, '-d', database, '-Fc', '--no-unlogged-table-data'],
                                stdout=output, stderr=subprocess.PIPE)
    if result.returncode or path.stat().st_size == 0:
        raise RuntimeError('Database backup failed.')
    with path.open('rb') as source:
        listing = subprocess.run([docker(), 'exec', '-i', CONTAINER, 'pg_restore', '--list'],
                                 stdin=source, stdout=subprocess.PIPE, stderr=subprocess.PIPE)
    if listing.returncode or MARKERS[database].encode() not in listing.stdout:
        raise RuntimeError('Backup archive validation failed.')
    print(path)


def export_studies():
    folder = DATA / 'study-exports'
    folder.mkdir(parents=True, exist_ok=True)
    stamp = datetime.now(timezone.utc).strftime('%Y%m%dT%H%M%S%fZ')
    path = folder / f'study-{stamp}.jsonl'
    draft = None
    try:
        with admin_connection(V2_DATABASE) as con, con.transaction():
            with con.cursor(name='study_export') as rows, tempfile.NamedTemporaryFile(
                dir=folder, mode='w', encoding='utf-8', delete=False
            ) as output:
                draft = Path(output.name)
                rows.execute('SELECT payload FROM study_sessions ORDER BY received_at, session_id')
                for (session,) in rows:
                    output.write(json.dumps(session, ensure_ascii=False) + '\n')
        draft.replace(path)
    finally:
        if draft is not None:
            draft.unlink(missing_ok=True)
    print(path)


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument('action', choices=['prepare', 'grant', 'backup', 'export-studies'])
    parser.add_argument('--database', choices=sorted(MARKERS), default=V2_DATABASE)
    args = parser.parse_args()
    if args.action == 'prepare':
        prepare()
    elif args.action == 'grant':
        grant()
    elif args.action == 'backup':
        backup(args.database)
    else:
        export_studies()


if __name__ == '__main__':
    try:
        main()
    except Exception as error:
        # Driver errors can quote connection settings; print the kind only.
        print('v2 database action failed (' + type(error).__name__ + '). No private values were printed.')
        sys.exit(1)
