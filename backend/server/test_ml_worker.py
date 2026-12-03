"""ML worker job handling against a throwaway v2 database (no GPU, no models).

Uses TEST_DATABASE_URL or GOODMORNING_ADMIN_DATABASE_URL as an admin
connection; skipped when neither is set.
"""
import json
import os
import threading
import uuid
from pathlib import Path

import psycopg
import pytest
from psycopg import sql
from psycopg.conninfo import conninfo_to_dict, make_conninfo
from psycopg.rows import dict_row
from psycopg.types.json import Jsonb

from server import ml_worker

MIGRATIONS = Path(__file__).resolve().parents[1] / 'db' / 'migrations'
ADMIN_URL = os.getenv('TEST_DATABASE_URL') or os.getenv('GOODMORNING_ADMIN_DATABASE_URL')


@pytest.fixture
def database():
    if not ADMIN_URL:
        pytest.skip('TEST_DATABASE_URL is not set')
    name = 'goodmorning_worker_test_' + uuid.uuid4().hex[:12]
    with psycopg.connect(ADMIN_URL, autocommit=True) as admin:
        admin.execute(sql.SQL('CREATE DATABASE {}').format(sql.Identifier(name)))
    try:
        target = make_conninfo(**{**conninfo_to_dict(ADMIN_URL), 'dbname': name})
        with psycopg.connect(target, autocommit=True) as setup:
            for path in sorted(MIGRATIONS.glob('*.sql')):
                setup.execute(path.read_text(encoding='utf-8'))
        yield target
    finally:
        assert name.startswith('goodmorning_worker_test_')
        with psycopg.connect(ADMIN_URL, autocommit=True) as admin:
            admin.execute(sql.SQL('DROP DATABASE {} WITH (FORCE)').format(sql.Identifier(name)))


@pytest.fixture
def con(database):
    with psycopg.connect(database, autocommit=True, row_factory=dict_row) as connection:
        yield connection


def queue_job(con, name='포치타 키링', background='auto', goods=None):
    user = con.execute("INSERT INTO users(kind) VALUES ('visitor') RETURNING id").fetchone()['id']
    job_id = uuid.uuid4()
    options = {'asset_id': job_id.hex, 'name': name, 'engine': 'sam2-gaussian', 'background': background,
               'box': [0.1, 0.1, 0.9, 0.9], 'source': f'assets/{job_id.hex}/source.png', 'goods': goods or {}}
    con.execute("""INSERT INTO ml_jobs(id, user_id, kind, state, progress, message, input)
                   VALUES (%s, %s, 'sticker', 'queued', 0, '차례를 기다리고 있어요', %s)""", (job_id, user, Jsonb(options)))
    return job_id, user


def job_row(con, job_id):
    return con.execute('SELECT * FROM ml_jobs WHERE id = %s', (job_id,)).fetchone()


def test_completed_job_stores_sticker_and_ownership(con, tmp_path):
    job_id, user = queue_job(con)
    seen = []

    def make_sticker(image_path, output, options, progress):
        assert image_path == tmp_path / 'assets' / job_id.hex / 'source.png'
        assert options == {'name': '포치타 키링', 'engine': 'sam2-gaussian', 'background': 'auto', 'box': [0.1, 0.1, 0.9, 0.9]}
        progress(15, '사진에서 굿즈를 분리하고 있어요')
        seen.append(dict(job_row(con, job_id)))
        return {'engine': 'sam2-gaussian', 'vertices': 12}

    assert ml_worker.run_pending(con, 'test-worker', tmp_path, make_sticker) == 1
    assert (seen[0]['state'], seen[0]['progress'], seen[0]['message'], seen[0]['worker']) == (
        'running', 15, '사진에서 굿즈를 분리하고 있어요', 'test-worker')
    row = job_row(con, job_id)
    assert (row['state'], row['progress'], row['message'], row['sticker_id']) == ('completed', 100, '내 보물함에 저장했어요!', job_id.hex)
    sticker = con.execute('SELECT * FROM stickers WHERE id = %s', (job_id.hex,)).fetchone()
    assert (sticker['kind'], sticker['name'], sticker['creator_id'], sticker['metadata']) == (
        'sticker', '포치타 키링', user, {'engine': 'sam2-gaussian', 'vertices': 12})
    owner = con.execute('SELECT user_id, origin, trashed_at FROM sticker_ownership WHERE sticker_id = %s', (job_id.hex,)).fetchone()
    assert owner == {'user_id': user, 'origin': 'created', 'trashed_at': None}
    assert ml_worker.run_pending(con, 'test-worker', tmp_path, make_sticker) == 0


def test_completed_job_stores_confirmed_goods(con, tmp_path):
    goods = {'title': '등신대 피카츄 인형 스마일', 'url': 'https://www.apppokemon.com/info/20210319/list.pdf',
             'source': '포켓몬 공식 상품 목록', 'barcode': '04521329188485', 'confirmed_by_user': True,
             'match_method': 'manual', 'confirmed_at': 1800000000}
    job_id, user = queue_job(con, goods=goods)
    assert ml_worker.run_pending(con, 'w', tmp_path, lambda *args: {'engine': 'sam2-gaussian'}) == 1
    sticker = con.execute('SELECT metadata FROM stickers WHERE id = %s', (job_id.hex,)).fetchone()
    assert sticker['metadata'] == {'engine': 'sam2-gaussian', 'goods': goods}
    linked = con.execute('SELECT * FROM sticker_goods WHERE sticker_id = %s', (job_id.hex,)).fetchone()
    assert (linked['user_id'], linked['gtin'], linked['match_method'], linked['product_id'], linked['snapshot']) == (
        user, '04521329188485', 'manual', None, goods)


def test_raw_or_empty_goods_are_not_linked(con, tmp_path):
    raw, _ = queue_job(con, goods={'goods_search_id': 'abc'})
    empty, _ = queue_job(con)
    assert ml_worker.run_pending(con, 'w', tmp_path, lambda *args: {}) == 2
    assert con.execute('SELECT count(*) AS n FROM sticker_goods').fetchone()['n'] == 0
    for job_id in (raw, empty):
        assert 'goods' not in con.execute('SELECT metadata FROM stickers WHERE id = %s', (job_id.hex,)).fetchone()['metadata']


@pytest.mark.parametrize('error, message', [
    (ValueError('분리된 굿즈가 너무 작아요.'), '분리된 굿즈가 너무 작아요.'),
    (RuntimeError('SAM 2 모델이 없습니다.'), 'SAM 2 모델이 없습니다.'),
    (KeyError('secret detail'), ml_worker.GENERIC_FAILURE),
])
def test_failed_job_keeps_user_facing_message_only(con, tmp_path, error, message):
    job_id, _ = queue_job(con)

    def make_sticker(image_path, output, options, progress):
        progress(35, '굿즈의 깊이를 추정하고 있어요')
        raise error

    assert ml_worker.run_pending(con, 'test-worker', tmp_path, make_sticker) == 1
    row = job_row(con, job_id)
    assert (row['state'], row['progress'], row['message'], row['sticker_id']) == ('failed', 0, message, None)
    assert row['finished_at'] is not None
    assert con.execute('SELECT count(*) AS n FROM stickers').fetchone()['n'] == 0


def test_bad_asset_id_fails_without_touching_files(con, tmp_path):
    job_id, _ = queue_job(con)
    con.execute("UPDATE ml_jobs SET input = jsonb_set(input, '{asset_id}', '\"../escape\"') WHERE id = %s", (job_id,))
    ml_worker.run_pending(con, 'w', tmp_path, lambda *args: pytest.fail('must not run'))
    assert job_row(con, job_id)['state'] == 'failed'


def test_claim_skips_jobs_locked_by_another_worker(con, database):
    first, _ = queue_job(con, 'first')
    second, _ = queue_job(con, 'second')
    with psycopg.connect(database, row_factory=dict_row) as other:
        locked = other.execute("SELECT id FROM ml_jobs WHERE id = %s FOR UPDATE", (first,)).fetchone()
        assert locked['id'] == first
        claimed = ml_worker.claim_job(con, 'worker-b')
        assert claimed['id'] == second
        assert ml_worker.claim_job(con, 'worker-b') is None
        other.rollback()
    assert ml_worker.claim_job(con, 'worker-a')['id'] == first
    assert ml_worker.claim_job(con, 'worker-a') is None
    assert job_row(con, first)['worker'] == 'worker-a'


def test_work_forever_wakes_on_notify(database, tmp_path):
    stop = threading.Event()
    done = threading.Event()

    def make_sticker(image_path, output, options, progress):
        done.set()
        return {}

    thread = threading.Thread(target=ml_worker.work_forever, args=(database, tmp_path, make_sticker, stop), daemon=True)
    thread.start()
    with psycopg.connect(database, autocommit=True, row_factory=dict_row) as con:
        job_id, _ = queue_job(con)
        con.execute("SELECT pg_notify('ml_jobs', %s)", (str(job_id),))
        assert done.wait(10)
        stop.set()
        thread.join(15)
        assert job_row(con, job_id)['state'] == 'completed'


class FakeSegmenter:
    def status(self):
        return {'model_ready': True, 'device_id': 0}


class FakeEstimator:
    def ready(self):
        return False


def test_studio_preview_is_single_and_reports_pipeline_errors():
    def previewer(image, segmenter, box):
        if box[0] > 0.4:
            raise ValueError('분리된 굿즈가 너무 작아요.')
        return b'png:' + str(image.size).encode()

    from PIL import Image
    import io
    buffer = io.BytesIO()
    Image.new('RGB', (40, 30)).save(buffer, 'PNG')
    studio = ml_worker.Studio(FakeSegmenter(), FakeEstimator(), previewer)
    assert studio.health()['photo_ready'] is True and studio.health()['depth_ready'] is False
    assert studio.preview(buffer.getvalue(), [0, 0, 1, 1]) == (200, b'png:(40, 30)', 'image/png')
    status, body, _ = studio.preview(buffer.getvalue(), [0.5, 0, 1, 1])
    assert (status, json.loads(body)) == (422, {'detail': '분리된 굿즈가 너무 작아요.'})
    studio.slot.acquire()
    assert studio.preview(buffer.getvalue(), [0, 0, 1, 1])[0] == 429
    studio.slot.release()


def test_local_http_serves_health_and_preview():
    import io
    import urllib.error
    import urllib.request
    from PIL import Image
    buffer = io.BytesIO()
    Image.new('RGB', (40, 30)).save(buffer, 'PNG')
    studio = ml_worker.Studio(FakeSegmenter(), FakeEstimator(), lambda image, segmenter, box: json.dumps(box).encode())
    server = ml_worker.serve_studio(studio, ('127.0.0.1', 0))
    base = f'http://127.0.0.1:{server.server_address[1]}'
    try:
        with urllib.request.urlopen(base + '/health', timeout=5) as reply:
            assert json.loads(reply.read())['photo_ready'] is True
        request = urllib.request.Request(base + '/preview', data=buffer.getvalue(), method='POST',
                                         headers={'X-Sticker-Box': '[0.1,0.2,0.9,0.8]', 'Content-Type': 'image/png'})
        with urllib.request.urlopen(request, timeout=5) as reply:
            assert (reply.headers['Content-Type'], json.loads(reply.read())) == ('image/png', [0.1, 0.2, 0.9, 0.8])
        with pytest.raises(urllib.error.HTTPError) as missing:
            urllib.request.urlopen(base + '/other', timeout=5)
        assert missing.value.code == 404
    finally:
        server.shutdown()
        server.server_close()
