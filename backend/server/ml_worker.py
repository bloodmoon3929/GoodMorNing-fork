"""AI worker for the Rust API (v2 database).

The Rust API queues sticker jobs in `ml_jobs` and sends `NOTIFY ml_jobs`.
This worker claims one job at a time with `FOR UPDATE SKIP LOCKED` (several
workers never take the same job), runs the existing SAM 2.1 → YOLO depth →
GLB pipeline (`stickers.generate`), reports progress in the job row, and on
success stores the sticker and its ownership, and the goods the collector
confirmed when queuing (resolved by the Rust API into `input.goods`) as
`metadata.goods` and a `sticker_goods` row. It also serves the PC-local
HTTP the Rust API calls: `GET /health` and `POST /preview` (one at a time).

Run from `backend/`:  python -m server.ml_worker
Needs GOODMORNING_V2_DATABASE_URL; GOODMORNING_DATA as for the Python API.
"""
import io
import json
import logging
import os
import re
import socket
import threading
import uuid
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path

import psycopg
from psycopg.rows import dict_row
from psycopg.types.json import Jsonb

ROOT = Path(__file__).resolve().parents[2]  # repository root
CHANNEL = 'ml_jobs'
POLL_SECONDS = 5
RECONNECT_SECONDS = 5
ADDRESS = ('127.0.0.1', 8789)
MAX_PREVIEW_BYTES = 16 * 1024 * 1024
ASSET_ID = re.compile(r'^[A-Za-z0-9_-]{1,80}$')
COMPLETED = '내 보물함에 저장했어요!'
GENERIC_FAILURE = '변환 중 오류가 발생했어요. 다른 사진으로 다시 시도해 주세요.'
PREVIEW_BUSY = '다른 사진을 분리하고 있어요. 잠시 후 다시 시도해 주세요.'
log = logging.getLogger('goodmorning.ml_worker')


def data_dir():
    return Path(os.getenv('GOODMORNING_DATA', str(ROOT / 'data'))).resolve()


# ------------------------------------------------------------------ jobs
def claim_job(con, worker_id):
    """Takes the oldest queued job and marks it running, or returns None."""
    with con.transaction():
        job = con.execute("""SELECT id, user_id, input FROM ml_jobs WHERE state = 'queued'
                             ORDER BY created_at, id LIMIT 1 FOR UPDATE SKIP LOCKED""").fetchone()
        if job is None:
            return None
        con.execute("""UPDATE ml_jobs SET state = 'running', worker = %s, started_at = now()
                       WHERE id = %s""", (worker_id, job['id']))
    return job


def report_progress(con, job_id, progress, message):
    con.execute("UPDATE ml_jobs SET progress = %s, message = %s WHERE id = %s AND state = 'running'",
                (progress, message, job_id))


GTIN = re.compile(r'^[0-9]{14}$')
MATCH_METHODS = ('manual', 'user_selected_recommendation', 'barcode')


def confirmed_goods(options):
    """The goods resolved at queue time, or None (older jobs kept raw form fields)."""
    goods = options.get('goods')
    if not isinstance(goods, dict) or goods.get('match_method') not in MATCH_METHODS or not goods.get('title'):
        return None
    return goods


def link_goods(con, sticker_id, user_id, goods):
    barcode = goods.get('barcode') if isinstance(goods.get('barcode'), str) and GTIN.fullmatch(goods['barcode']) else None
    try:
        product = str(uuid.UUID(str(goods['product_id']))) if goods.get('product_id') else None
    except ValueError:
        product = None
    if product and not con.execute('SELECT 1 FROM products WHERE id = %s', (product,)).fetchone():
        product = None
    con.execute("""INSERT INTO sticker_goods(sticker_id, user_id, product_id, gtin, match_method, snapshot)
                   VALUES (%s, %s, %s, %s, %s, %s) ON CONFLICT (sticker_id, user_id) DO NOTHING""",
                (sticker_id, user_id, product, barcode, goods['match_method'], Jsonb(goods)))


def complete_job(con, job, info):
    """Stores the sticker (with its goods), gives it to the job's owner and closes the job."""
    options = job['input']
    sticker_id = options['asset_id']
    goods = confirmed_goods(options)
    if goods is not None:
        info = {**info, 'goods': goods}
    with con.transaction():
        con.execute("""INSERT INTO stickers(id, kind, name, engine, creator_id, metadata)
                       VALUES (%s, 'sticker', %s, %s, %s, %s)""",
                    (sticker_id, options['name'], options.get('engine', 'sam2-gaussian'), job['user_id'], Jsonb(info)))
        con.execute("INSERT INTO sticker_ownership(sticker_id, user_id, origin) VALUES (%s, %s, 'created')",
                    (sticker_id, job['user_id']))
        if goods is not None:
            link_goods(con, sticker_id, job['user_id'], goods)
        con.execute("""UPDATE ml_jobs SET state = 'completed', progress = 100, message = %s, sticker_id = %s,
                       finished_at = now() WHERE id = %s""", (COMPLETED, sticker_id, job['id']))


def failure_message(error):
    """Pipeline errors are written for collectors; anything else is generic."""
    if isinstance(error, (ValueError, RuntimeError)) and str(error):
        return str(error)
    return GENERIC_FAILURE


def fail_job(con, job_id, error):
    con.execute("""UPDATE ml_jobs SET state = 'failed', progress = 0, message = %s, finished_at = now()
                   WHERE id = %s""", (failure_message(error), job_id))


def process_job(con, job, data, make_sticker):
    """Runs one claimed job. make_sticker(image_path, output, options, progress) -> info."""
    options = job['input']
    try:
        if not ASSET_ID.fullmatch(str(options.get('asset_id', ''))):
            raise ValueError('작업 정보가 올바르지 않아요. 다시 시도해 주세요.')
        folder = Path(data) / 'assets' / options['asset_id']
        settings = {'name': options['name'], 'engine': options.get('engine', 'sam2-gaussian'),
                    'background': options.get('background', 'auto'), 'box': options.get('box')}
        info = make_sticker(folder / 'source.png', folder, settings,
                            lambda number, message: report_progress(con, job['id'], number, message))
        complete_job(con, job, info)
        return True
    except Exception as error:
        log.exception('Sticker generation failed for job %s', job['id'])
        fail_job(con, job['id'], error)
        return False


def run_pending(con, worker_id, data, make_sticker):
    """Processes queued jobs until none is left; returns how many ran."""
    count = 0
    while (job := claim_job(con, worker_id)) is not None:
        process_job(con, job, data, make_sticker)
        count += 1
    return count


def work_forever(url, data, make_sticker, stop=None):
    """LISTEN for new jobs, polling every few seconds as a fallback."""
    stop = stop or threading.Event()
    worker_id = f'{socket.gethostname()}-{os.getpid()}'
    while not stop.is_set():
        try:
            with psycopg.connect(url, autocommit=True, row_factory=dict_row) as con:
                con.execute(f'LISTEN {CHANNEL}')
                while not stop.is_set():
                    run_pending(con, worker_id, data, make_sticker)
                    for _ in con.notifies(timeout=POLL_SECONDS, stop_after=1):
                        pass
        except psycopg.OperationalError:
            log.exception('Database connection lost; reconnecting')
            stop.wait(RECONNECT_SECONDS)


# ------------------------------------------------------------ local HTTP
class Studio:
    """Health and preview for the Rust API. Only one preview runs at a time."""

    def __init__(self, segmenter, estimator, previewer):
        self.segmenter = segmenter
        self.estimator = estimator
        self.previewer = previewer
        self.slot = threading.BoundedSemaphore(1)

    def health(self):
        gpu = self.segmenter.status()
        depth_ready = self.estimator.ready()
        return {'gpu': gpu, 'engine': 'sam2-gaussian', 'photo_ready': gpu['model_ready'], 'depth_ready': depth_ready,
                'pipeline': ('SAM 2.1 → YOLO26n-depth → depth-based 2.5D mesh → glossy GLB'
                             if depth_ready else 'SAM 2.1 → silhouette fallback → glossy GLB')}

    def preview(self, png, box):
        """(status, body bytes, content type) for a PNG and its crop box."""
        if not self.slot.acquire(blocking=False):
            return 429, json_bytes({'detail': PREVIEW_BUSY}), 'application/json'
        try:
            from PIL import Image
            image = Image.open(io.BytesIO(png)).convert('RGBA')
            return 200, self.previewer(image, self.segmenter, box), 'image/png'
        except (ValueError, RuntimeError) as error:
            return 422, json_bytes({'detail': failure_message(error)}), 'application/json'
        finally:
            self.slot.release()


def json_bytes(value):
    return json.dumps(value, ensure_ascii=False).encode('utf-8')


class WorkerHandler(BaseHTTPRequestHandler):
    server_version = 'GoodMorningWorker'

    def do_GET(self):
        if self.path != '/health':
            return self.reply(404, json_bytes({'detail': 'Not Found'}), 'application/json')
        self.reply(200, json_bytes(self.server.studio.health()), 'application/json')

    def do_POST(self):
        length = int(self.headers.get('Content-Length') or 0)
        if self.path != '/preview' or not 0 < length <= MAX_PREVIEW_BYTES:
            return self.reply(404, json_bytes({'detail': 'Not Found'}), 'application/json')
        png = self.rfile.read(length)
        try:
            box = json.loads(self.headers.get('X-Sticker-Box') or '[0, 0, 1, 1]')
        except ValueError:
            return self.reply(422, json_bytes({'detail': '굿즈를 감싸는 사각형을 선택해 주세요.'}), 'application/json')
        self.reply(*self.server.studio.preview(png, box))

    def reply(self, status, body, content_type):
        self.send_response(status)
        self.send_header('Content-Type', content_type)
        self.send_header('Content-Length', str(len(body)))
        self.end_headers()
        self.wfile.write(body)

    def log_message(self, format, *args):
        log.debug('%s %s', self.address_string(), format % args)


def serve_studio(studio, address=ADDRESS):
    server = ThreadingHTTPServer(address, WorkerHandler)
    server.studio = studio
    threading.Thread(target=server.serve_forever, daemon=True, name='ml-worker-http').start()
    return server


def main():
    logging.basicConfig(level=logging.INFO, format='%(asctime)s %(name)s %(levelname)s %(message)s')
    from .depth import DepthEstimator
    from .gpu import Segmenter
    from .stickers import generate, preview_image
    data = data_dir()
    segmenter = Segmenter(data / 'models' / 'sam2')
    estimator = DepthEstimator(data / 'models' / 'yolo-depth', segmenter.device_id)
    serve_studio(Studio(segmenter, estimator, preview_image))

    def make_sticker(image_path, output, options, progress):
        return generate(image_path, output, segmenter, options, progress, estimator)

    url = os.getenv('GOODMORNING_V2_DATABASE_URL')
    if not url:
        raise SystemExit('GOODMORNING_V2_DATABASE_URL is not set')
    log.info('AI worker listening on http://%s:%s and LISTEN %s', *ADDRESS, CHANNEL)
    work_forever(url, data, make_sticker)


if __name__ == '__main__':
    main()
