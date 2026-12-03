"""Offline product-role setup with a verified backup. Never prints credentials."""
from pathlib import Path
import sys

ROOT = Path(__file__).resolve().parents[2]  # repository root
sys.path.insert(0, str(ROOT / 'backend'))  # import server.* and scripts.*
from server import db, catalog_admin_db
from scripts import migrate_diary_structure as migration
from scripts.harden_database import restore_verify


def main():
    migration.stopped()
    migration.NEW_TABLES = set()
    with db.admin_connection() as con:
        if con.execute("SELECT 1 FROM jobs WHERE state IN ('queued','running') LIMIT 1").fetchone() or con.execute("SELECT 1 FROM goods_searches WHERE state='running' LIMIT 1").fetchone():
            raise RuntimeError('Wait for active work')
        before = migration.fingerprints(con)
    archive = migration.backup()
    restore_verify(archive, before)
    with db.admin_connection() as con:
        catalog_admin_db.provision(con, catalog_admin_db.password())
        after = migration.fingerprints(con)
        if any(after.get(k) != v for k, v in before.items()):
            raise RuntimeError('Existing rows changed')
    print('Product-only DB role installed. Backup restored and existing data verified. No account granted access.')


if __name__ == '__main__':
    try:
        main()
    except Exception as error:
        print('Product-role setup failed: ' + type(error).__name__ + '. No private values printed.')
        raise SystemExit(1)
