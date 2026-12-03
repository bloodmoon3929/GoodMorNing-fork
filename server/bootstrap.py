"""Initialize an empty PostgreSQL deployment with restricted runtime roles."""
from psycopg import connect
from psycopg.rows import dict_row

from . import catalog_admin_db, db, db_security


def initialize_empty_database():
    with connect(db.admin_url(), row_factory=dict_row) as con:
        con.execute("SELECT pg_advisory_xact_lock(hashtext('goodmorning-bootstrap'))")
        existing = con.execute("""
            SELECT 1 FROM pg_class
            WHERE relnamespace = 'public'::regnamespace AND relkind IN ('r', 'p')
            LIMIT 1
        """).fetchone()
        if existing:
            raise RuntimeError('Bootstrap requires an empty PostgreSQL database.')
        db_security.provision(con, db_security.credentials())
        catalog_admin_db.provision(con, catalog_admin_db.password())


if __name__ == '__main__':
    try:
        initialize_empty_database()
    except Exception as error:
        raise SystemExit(f'GoodMorNing database bootstrap failed ({type(error).__name__}).') from None
    print('GoodMorNing database and restricted roles are ready.')
