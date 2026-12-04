"""자유 사용 측정 기록을 받아 페이지(화면)별로 분석합니다.

    python analysis/analyze.py                       공유 서버에서 받아 전체 분석
    python analysis/analyze.py --page diary          다이어리 화면만 상세 보고
    python analysis/analyze.py --device mobile       휴대폰(폭 600px 미만) 세션만
    python analysis/analyze.py --since 2026-12-05    이 날짜(UTC) 이후 시작한 세션만
    python analysis/analyze.py --input 파일          서버 대신 파일 분석
                                                     (.jsonl 내보내기, 브라우저에서 받은 .json)
    python analysis/analyze.py --api 주소            다른 서버

화면·기능·작업의 한글 이름, 묶음, 이탈 단계(funnels), 첫 도달 시간(milestones)은
analysis/pages.json 에서 관리합니다. 결과는 analysis/results/<시각>/ 에 저장합니다
(Git 제외). report.html 을 브라우저로 열면 전체 보고서를 한 번에 볼 수 있습니다.

측정 기록에는 화면·기능 이름, 시각, 화면 대비 % 좌표, 스크롤 방향, 다이어리 장 번호,
누른 컨트롤의 종류와 앱 고정 문구, 서버 요청의 경로·결과만 있고 계정·입력한 글·사진·
GPS는 없습니다.
"""
import argparse
import base64
import csv
import html
import json
import math
import re
import statistics
import sys
import urllib.parse
import urllib.request
from collections import Counter, defaultdict
from datetime import datetime, timezone
from pathlib import Path

HERE = Path(__file__).resolve().parent
CATALOGUE = HERE / 'pages.json'
PAGES_CONFIG = 'https://niraaah.github.io/GoodMorNing/runtime-config.json'
STUDY_PATH = '/api/study/sessions'
PAGE_LIMIT = 50
USER_AGENT = 'goodmorning-study-analysis'
MOBILE_WIDTH = 600          # px: 이보다 좁으면 휴대폰
QUICK_EXIT_SECONDS = 3      # 이보다 짧게 머물면 "바로 나감"
DEAD_TAP_MS = 1000          # 탭 뒤 이 시간 안에 아무 반응이 없으면 "반응 없는 탭"
RAGE_TAPS = 3               # 이만큼 이상을
RAGE_WINDOW_MS = 1000       # 이 시간 안에
RAGE_RADIUS_PCT = 6         # 이 반경(화면 %) 안에서 누르면 "연타"
BOUNCE_SECONDS = 5          # A→B→A 에서 B에 이보다 짧게 머물면 "왔다 갔다"
RESPONSES = {'screen_view', 'action', 'page_view', 'api', 'result'}
SESSION_END = '(측정 종료)'
SESSION_START = '(측정 시작)'
NO_LABEL = '(이름 없음)'


# ================================================================ 불러오기

def read_json(url):
    request = urllib.request.Request(url, headers={'User-Agent': USER_AGENT, 'Accept': 'application/json'})
    with urllib.request.urlopen(request, timeout=60) as response:
        return json.load(response)


def find_api():
    api = read_json(PAGES_CONFIG).get('apiBase', '').rstrip('/')
    if not api:
        raise SystemExit('runtime-config.json 에 apiBase 가 없습니다. --api 로 주소를 주세요.')
    return api


def download(api):
    rows, cursor = [], None
    while True:
        query = {'limit': PAGE_LIMIT, **({'after': cursor} if cursor else {})}
        page = read_json(f'{api}{STUDY_PATH}?{urllib.parse.urlencode(query)}')
        rows.extend(page['sessions'])
        print(f'  {len(rows)}개 받음', file=sys.stderr)
        cursor = page.get('next')
        if not cursor:
            return rows


def load_file(path):
    text = Path(path).read_text(encoding='utf-8').strip()
    if not text:
        return []
    if text.startswith('['):
        items = json.loads(text)
    elif text.startswith('{') and '\n' not in text:
        items = [json.loads(text)]
    else:
        items = [json.loads(line) for line in text.splitlines() if line.strip()]
    return [item if 'session' in item else {'session_id': item.get('session_id'), 'received_at': None, 'session': item}
            for item in items]


class Catalogue:
    def __init__(self, path):
        data = json.loads(path.read_text(encoding='utf-8'))
        self.pages = data.get('pages', {})
        self.actions = data.get('actions', {})
        self.tasks = data.get('tasks', {})
        self.groups = data.get('groups', [])
        self.funnels = data.get('funnels', {})
        self.milestones = data.get('milestones', {})

    def page(self, key):
        if key.startswith('('):
            return key
        entry = self.pages.get(key)
        return f'{entry["name"]} ({key})' if entry else f'{key} (미등록)'

    def page_name(self, key):
        entry = self.pages.get(key)
        return entry['name'] if entry else f'{key} (미등록)'

    def group(self, key):
        return (self.pages.get(key) or {}).get('group', '(미등록)')

    def action(self, key):
        name = self.actions.get(key)
        return f'{name} ({key})' if name else f'{key} (미등록)'

    def task(self, key):
        name = self.tasks.get(key)
        return f'{name} ({key})' if name else f'{key} (미등록)'

    def step(self, step):
        kind, _, rest = step.partition(':')
        if kind == 'screen':
            return f'화면 {self.page(rest)}'
        if kind == 'action':
            return f'기능 {self.action(rest)}'
        if kind == 'result':
            task, _, outcome = rest.partition(':')
            return f'{self.task(task)} {"성공" if outcome == "success" else "실패"}'
        if kind == 'page':
            return f'다이어리 {rest}장'
        return step


# ================================================================ 고르기

def parse_time(text):
    return datetime.fromisoformat(text.replace('Z', '+00:00')) if text else None


def session_width(session):
    widths = [event['data']['viewport_width'] for event in session.get('events', [])
              if (event.get('data') or {}).get('viewport_width')]
    return int(statistics.median(widths)) if widths else None


def device_of(session):
    width = session_width(session)
    return 'unknown' if width is None else ('mobile' if width < MOBILE_WIDTH else 'desktop')


def keep(row, args):
    session = row['session']
    started = parse_time(session.get('started_at'))
    if args.since and (not started or started < args.since):
        return False
    if args.until and (not started or started >= args.until):
        return False
    return not args.device or device_of(session) == args.device


# ================================================================ 세션 하나 해석

def visits_of(events):
    """같은 화면에 연속으로 머문 구간: [화면, 시작 ms, 끝 ms]."""
    runs = []
    for event in events:
        at = event.get('t_session_ms', 0)
        if runs:
            runs[-1][2] = at
        if runs and runs[-1][0] == event['screen']:
            continue
        runs.append([event['screen'], at, at])
    return runs


def page_runs(events):
    """다이어리에서 같은 장에 머문 구간: [장, 시작 ms, 끝 ms]."""
    runs, open_run = [], False
    for event in events:
        at = event.get('t_session_ms', 0)
        page = event.get('page') if event['screen'] == 'diary' else None
        if open_run:
            runs[-1][2] = at
        if page is None:
            open_run = False
            continue
        if open_run and runs[-1][0] == page:
            continue
        runs.append([page, at, at])
        open_run = True
    return runs


def element_name(data):
    element = data.get('element')
    if not element:
        return '(빈 곳)'
    return f'{element.get("label") or NO_LABEL} [{element["role"]}]'


def is_tap(event):
    return event['event'] == 'pointer' and (event.get('data') or {}).get('gesture') == 'tap'


def responded(events, index):
    at = events[index].get('t_session_ms', 0)
    screen = events[index]['screen']
    for later in events[index + 1:]:
        if later.get('t_session_ms', 0) - at > DEAD_TAP_MS:
            return False
        if later['event'] in RESPONSES or later['screen'] != screen:
            return True
    return False


def rage_clusters(events):
    taps = [event for event in events if is_tap(event) and (event.get('data') or {}).get('x_pct') is not None]
    clusters, index = [], 0
    while index < len(taps):
        first = taps[index]
        group = [first]
        for later in taps[index + 1:]:
            if later['t_session_ms'] - first['t_session_ms'] > RAGE_WINDOW_MS:
                break
            if math.dist((first['data']['x_pct'], first['data']['y_pct']), (later['data']['x_pct'], later['data']['y_pct'])) <= RAGE_RADIUS_PCT:
                group.append(later)
        if len(group) >= RAGE_TAPS:
            clusters.append(group)
            index += len(group)
            continue
        index += 1
    return clusters


def step_hits(event):
    """이 이벤트가 만족하는 funnel/milestone 단계들."""
    data = event.get('data') or {}
    hits = {f'screen:{event["screen"]}'}
    if event['event'] == 'action':
        hits.add(f'action:{event.get("target", "")}')
    if event['event'] == 'result':
        hits.add(f'result:{event.get("target", "")}:{data.get("result")}')
    if event.get('page') is not None:
        hits.add(f'page:{event["page"]}')
    return hits


# ================================================================ 모으기

class PageStats:
    def __init__(self):
        self.sessions = set()
        self.visits = 0
        self.seconds = []
        self.came_from = Counter()
        self.went_to = Counter()
        self.last_screen = 0
        self.actions = Counter()
        self.action_sessions = defaultdict(set)
        self.gestures = Counter()
        self.kinds = Counter()
        self.scrolls = Counter()
        self.pointers = []
        self.elements = Counter()
        self.dead_elements = Counter()
        self.dead_taps = 0
        self.rage = 0
        self.requests = Counter()
        self.failed_requests = Counter()
        self.errors = Counter()
        self.by_device = defaultdict(lambda: {'sessions': set(), 'seconds': [], 'taps': 0, 'dead': 0, 'drags': 0, 'cancelled': 0})


class Study:
    def __init__(self):
        self.pages = defaultdict(PageStats)
        self.sessions = []
        self.transitions = Counter()
        self.bounces = Counter()
        self.diary_pages = defaultdict(lambda: {'sessions': set(), 'views': 0, 'seconds': 0.0, 'edits': 0, 'taps': 0,
                                                'dead': 0, 'actions': Counter()})
        self.requests = defaultdict(lambda: {'count': 0, 'failures': 0, 'statuses': Counter(), 'ms': [], 'screens': Counter()})
        self.results = defaultdict(lambda: {'success': 0, 'failure': 0, 'cancelled': 0, 'reasons': Counter(), 'sessions': set()})
        self.errors = defaultdict(lambda: {'count': 0, 'sessions': set(), 'screens': Counter()})
        self.features = defaultdict(set)
        self.first_hits = []          # 세션마다 {단계: 처음 ms}
        self.ordered_hits = []        # 세션마다 [(ms, 단계 집합)]
        self.devices = Counter()


def add_session(study, row):
    session = row['session']
    sid = session['session_id']
    device = device_of(session)
    study.devices[device] += 1
    events = sorted(session.get('events', []), key=lambda event: event['seq'])
    runs = visits_of(events)
    add_visits(study, sid, device, runs)
    add_diary_pages(study, sid, events)
    counts = add_events(study, sid, device, events)
    add_hits(study, events)
    started, ended = parse_time(session.get('started_at')), parse_time(session.get('ended_at'))
    study.sessions.append({
        'session_id': sid, 'received_at': row.get('received_at'),
        'started_at': session.get('started_at'), 'ended_at': session.get('ended_at'),
        'duration_s': round((ended - started).total_seconds(), 1) if started and ended else '',
        'device': device, 'viewport_width': session_width(session) or '',
        'events': len(events), 'pages_visited': len({run[0] for run in runs}), 'page_changes': max(len(runs) - 1, 0),
        'last_page': runs[-1][0] if runs else '', 'diary_pages_seen': len({run[0] for run in page_runs(events)}),
        'actions': counts['action'], 'taps': counts['tap'], 'dead_taps': counts['dead'], 'rage_taps': counts['rage'],
        'drags': counts['drag'], 'cancelled': counts['cancelled'], 'scrolls': counts['scroll'],
        'requests': counts['api'], 'failed_requests': counts['api_failed'], 'errors': counts['error'],
        'resumed': counts['session_resumed'], 'storage_incomplete': session.get('storage_incomplete', False),
    })


def add_visits(study, sid, device, runs):
    for index, (screen, start, end) in enumerate(runs):
        stats = study.pages[screen]
        stats.sessions.add(sid)
        stats.visits += 1
        stats.seconds.append((end - start) / 1000)
        stats.by_device[device]['sessions'].add(sid)
        stats.by_device[device]['seconds'].append((end - start) / 1000)
        previous = runs[index - 1][0] if index else SESSION_START
        following = runs[index + 1][0] if index + 1 < len(runs) else SESSION_END
        stats.came_from[previous] += 1
        stats.went_to[following] += 1
        if index:
            study.transitions[(previous, screen)] += 1
        if 0 < index < len(runs) - 1 and runs[index - 1][0] == runs[index + 1][0] and (end - start) / 1000 < BOUNCE_SECONDS:
            study.bounces[(runs[index - 1][0], screen)] += 1
    if runs:
        study.pages[runs[-1][0]].last_screen += 1


def add_diary_pages(study, sid, events):
    for page, start, end in page_runs(events):
        study.diary_pages[page]['sessions'].add(sid)
        study.diary_pages[page]['seconds'] += (end - start) / 1000
    for event in events:
        page = event.get('page') if event['screen'] == 'diary' else None
        if page is None:
            continue
        stats = study.diary_pages[page]
        data = event.get('data') or {}
        if event['event'] == 'page_view':
            stats['views'] += 1
            stats['edits'] += 1 if data.get('editing') else 0
        if event['event'] == 'action':
            stats['actions'][event.get('target', '')] += 1


def add_events(study, sid, device, events):
    counts = Counter()
    rage_seqs = {tap['seq'] for cluster in rage_clusters(events) for tap in cluster}
    for cluster in rage_clusters(events):
        study.pages[cluster[0]['screen']].rage += 1
        counts['rage'] += 1
    for index, event in enumerate(events):
        stats = study.pages[event['screen']]
        data = event.get('data') or {}
        counts[event['event']] += 1
        kind = event['event']
        if kind == 'action':
            stats.actions[event.get('target', '')] += 1
            stats.action_sessions[event.get('target', '')].add(sid)
            study.features[event.get('target', '')].add(sid)
        if kind == 'scroll':
            stats.scrolls[f"{data.get('axis', '?')}-{data.get('direction', '?')}"] += 1
        if kind == 'pointer':
            add_pointer(study, sid, device, events, index, counts, rage_seqs)
        if kind == 'api':
            add_request(study, stats, event, data, counts)
        if kind == 'result':
            outcome = study.results[event.get('target', '')]
            outcome[data.get('result', 'failure')] += 1
            outcome['sessions'].add(sid)
            if data.get('reason'):
                outcome['reasons'][data['reason']] += 1
        if kind == 'error':
            failure = study.errors[data.get('error_type', 'other')]
            failure['count'] += 1
            failure['sessions'].add(sid)
            failure['screens'][event['screen']] += 1
            stats.errors[data.get('error_type', 'other')] += 1
    return counts


def add_pointer(study, sid, device, events, index, counts, rage_seqs):
    event = events[index]
    stats = study.pages[event['screen']]
    data = event.get('data') or {}
    gesture = data.get('gesture') or 'unknown'
    counts[gesture] += 1
    stats.gestures[gesture] += 1
    stats.kinds[data.get('kind') or 'unknown'] += 1
    by_device = stats.by_device[device]
    if gesture in ('tap', 'drag', 'cancelled'):
        by_device[{'tap': 'taps', 'drag': 'drags', 'cancelled': 'cancelled'}[gesture]] += 1
    dead = False
    if gesture == 'tap':
        name = element_name(data)
        stats.elements[name] += 1
        typing = (data.get('element') or {}).get('role') == 'text_field'
        dead = not typing and not responded(events, index)
        if dead:
            counts['dead'] += 1
            stats.dead_taps += 1
            stats.dead_elements[name] += 1
            by_device['dead'] += 1
        page = event.get('page') if event['screen'] == 'diary' else None
        if page is not None:
            study.diary_pages[page]['taps'] += 1
            study.diary_pages[page]['dead'] += 1 if dead else 0
    stats.pointers.append({
        'session_id': sid, 'seq': event['seq'], 't_session_ms': event.get('t_session_ms'),
        'screen': event['screen'], 'page': event.get('page', ''), 'gesture': gesture, 'kind': data.get('kind'),
        'x_pct': data.get('x_pct'), 'y_pct': data.get('y_pct'),
        'end_x_pct': data.get('end_x_pct'), 'end_y_pct': data.get('end_y_pct'),
        'element': element_name(data) if gesture == 'tap' else '', 'dead': dead, 'rage': event['seq'] in rage_seqs,
        'viewport_width': data.get('viewport_width'), 'viewport_height': data.get('viewport_height'),
    })


def add_request(study, stats, event, data, counts):
    key = (data.get('method', '?'), data.get('route', '?'))
    request = study.requests[key]
    request['count'] += 1
    request['statuses'][data.get('status', 0)] += 1
    request['ms'].append(data.get('duration_ms', 0))
    request['screens'][event['screen']] += 1
    stats.requests[key] += 1
    if data.get('result') == 'failure':
        counts['api_failed'] += 1
        request['failures'] += 1
        stats.failed_requests[key] += 1


def add_hits(study, events):
    first, ordered = {}, []
    for event in events:
        hits = step_hits(event)
        ordered.append((event.get('t_session_ms', 0), hits))
        for hit in hits:
            first.setdefault(hit, event.get('t_session_ms', 0))
    study.first_hits.append(first)
    study.ordered_hits.append(ordered)


def funnel_counts(study, steps):
    reached = [0] * len(steps)
    for ordered in study.ordered_hits:
        position = 0
        for _, hits in ordered:
            if position < len(steps) and steps[position] in hits:
                reached[position] += 1
                position += 1
    return reached


# ================================================================ 표 만들기

def ratio(part, whole):
    return f'{100 * part / whole:.0f}%' if whole else '-'


def median(values):
    return round(statistics.median(values), 1) if values else 0


def page_rows(study, catalogue):
    total = len(study.sessions)
    rows = []
    for screen, stats in study.pages.items():
        taps = stats.gestures['tap']
        rows.append({
            'page': screen, 'name': catalogue.page_name(screen), 'group': catalogue.group(screen),
            'sessions': len(stats.sessions), 'reach': ratio(len(stats.sessions), total), 'visits': stats.visits,
            'total_s': round(sum(stats.seconds), 1), 'median_s': median(stats.seconds),
            'quick_exit': ratio(sum(1 for value in stats.seconds if value < QUICK_EXIT_SECONDS), len(stats.seconds)),
            'last_page_sessions': stats.last_screen, 'actions': sum(stats.actions.values()),
            'taps': taps, 'dead_taps': stats.dead_taps, 'dead_rate': ratio(stats.dead_taps, taps), 'rage': stats.rage,
            'drags': stats.gestures['drag'], 'cancelled': stats.gestures['cancelled'], 'scrolls': sum(stats.scrolls.values()),
            'requests': sum(stats.requests.values()), 'failed_requests': sum(stats.failed_requests.values()),
            'errors': sum(stats.errors.values()),
        })
    return sorted(rows, key=lambda row: -row['total_s'])


def device_rows(study, catalogue):
    rows = []
    for screen, stats in study.pages.items():
        for device, values in sorted(stats.by_device.items()):
            seconds = values['seconds']
            rows.append({
                'page': screen, 'name': catalogue.page_name(screen), 'device': device, 'sessions': len(values['sessions']),
                'reach': ratio(len(values['sessions']), study.devices[device]), 'median_s': median(seconds),
                'quick_exit': ratio(sum(1 for value in seconds if value < QUICK_EXIT_SECONDS), len(seconds)),
                'taps': values['taps'], 'dead_rate': ratio(values['dead'], values['taps']),
                'drags': values['drags'], 'cancel_rate': ratio(values['cancelled'], values['drags'] + values['cancelled']),
            })
    return rows


def diary_rows(study):
    total = len(study.sessions)
    return [{
        'page_no': page, 'sessions': len(values['sessions']), 'reach': ratio(len(values['sessions']), total),
        'views': values['views'], 'edit_views': values['edits'], 'seconds': round(values['seconds'], 1),
        'taps': values['taps'], 'dead_taps': values['dead'],
        'top_actions': ', '.join(f'{key}×{count}' for key, count in values['actions'].most_common(4)),
    } for page, values in sorted(study.diary_pages.items())]


def request_rows(study):
    return [{
        'method': method, 'route': route, 'count': values['count'], 'failures': values['failures'],
        'failure_rate': ratio(values['failures'], values['count']), 'median_ms': median(values['ms']),
        'max_ms': max(values['ms'] or [0]), 'statuses': ' '.join(f'{status}×{count}' for status, count in values['statuses'].most_common()),
        'screens': ', '.join(f'{screen}×{count}' for screen, count in values['screens'].most_common(3)),
    } for (method, route), values in sorted(study.requests.items(), key=lambda item: (-item[1]['failures'], -item[1]['count']))]


def result_rows(study, catalogue):
    return [{
        'task': task, 'name': catalogue.task(task), 'success': values['success'], 'failure': values['failure'],
        'cancelled': values['cancelled'], 'success_rate': ratio(values['success'], values['success'] + values['failure']),
        'sessions': len(values['sessions']), 'reasons': ', '.join(f'{key}×{count}' for key, count in values['reasons'].most_common()),
    } for task, values in sorted(study.results.items())]


def feature_rows(study, catalogue):
    total = len(study.sessions)
    known = set(catalogue.actions) | set(study.features)
    return sorted(({
        'action': action, 'name': catalogue.action(action), 'sessions': len(study.features.get(action, ())),
        'discovery': ratio(len(study.features.get(action, ())), total),
    } for action in known), key=lambda row: (-row['sessions'], row['action']))


def milestone_rows(study, catalogue):
    rows = []
    for name, step in catalogue.milestones.items():
        times = [hits[step] / 1000 for hits in study.first_hits if step in hits]
        rows.append({'milestone': name, 'step': catalogue.step(step), 'sessions': len(times),
                     'reach': ratio(len(times), len(study.sessions)), 'median_s': median(times),
                     'min_s': round(min(times), 1) if times else '', 'max_s': round(max(times), 1) if times else ''})
    return rows


def funnel_rows(study, catalogue):
    rows = []
    for name, steps in catalogue.funnels.items():
        reached = funnel_counts(study, steps)
        for index, (step, count) in enumerate(zip(steps, reached)):
            before = len(study.sessions) if index == 0 else reached[index - 1]
            rows.append({'funnel': name, 'order': index + 1, 'step': catalogue.step(step), 'sessions': count,
                         'from_previous': ratio(count, before), 'from_start': ratio(count, len(study.sessions))})
    return rows


# ================================================================ 파일 쓰기

def write_csv(path, rows, fields=None):
    fields = fields or (list(rows[0]) if rows else ['empty'])
    with path.open('w', encoding='utf-8-sig', newline='') as output:
        writer = csv.DictWriter(output, fieldnames=fields)
        writer.writeheader()
        writer.writerows(rows)


POINTER_FIELDS = ['session_id', 'seq', 't_session_ms', 'screen', 'page', 'gesture', 'kind', 'x_pct', 'y_pct',
                  'end_x_pct', 'end_y_pct', 'element', 'dead', 'rage', 'viewport_width', 'viewport_height']


def plotter():
    try:
        import matplotlib
        matplotlib.use('Agg')
        import matplotlib.pyplot as plt
        return plt
    except ImportError:
        return None


def draw_heatmap(plt, path, title, points):
    points = [point for point in points if point['x_pct'] is not None and point['gesture'] in ('tap', 'drag')]
    if not plt or not points:
        return False
    figure, axis = plt.subplots(figsize=(4, 7))
    styles = (('tap', '#d1495b', 'tap'), ('drag', '#2e86ab', 'drag'))
    for gesture, colour, name in styles:
        chosen = [point for point in points if point['gesture'] == gesture and not point['dead']]
        axis.scatter([point['x_pct'] for point in chosen], [point['y_pct'] for point in chosen],
                     s=18, alpha=0.35, c=colour, label=f'{name} ({len(chosen)})')
        for point in chosen:
            if point['end_x_pct'] is not None:
                axis.annotate('', xy=(point['end_x_pct'], point['end_y_pct']), xytext=(point['x_pct'], point['y_pct']),
                              arrowprops={'arrowstyle': '->', 'color': colour, 'alpha': 0.25, 'lw': 0.8})
    dead = [point for point in points if point['dead']]
    axis.scatter([point['x_pct'] for point in dead], [point['y_pct'] for point in dead],
                 s=40, marker='x', c='#222222', label=f'no response ({len(dead)})')
    rage = [point for point in points if point['rage']]
    axis.scatter([point['x_pct'] for point in rage], [point['y_pct'] for point in rage],
                 s=90, facecolors='none', edgecolors='#ff7f0e', label=f'rage ({len(rage)})')
    axis.set_xlim(0, 100)
    axis.set_ylim(100, 0)
    axis.set_title(title)
    axis.set_xlabel('x % of screen')
    axis.set_ylabel('y % of screen')
    axis.legend(loc='lower right', fontsize=7)
    figure.tight_layout()
    figure.savefig(path, dpi=120)
    plt.close(figure)
    return True


def table(header, rows):
    if not rows:
        return ['없음']
    return [f'| {" | ".join(header)} |', f'|{"---|" * len(header)}',
            *[f'| {" | ".join(str(cell).replace("|", "/") for cell in row)} |' for row in rows]]


def write_page(folder, screen, stats, row, study, catalogue, plt):
    folder.mkdir(parents=True, exist_ok=True)
    actions = [{'action': target, 'name': catalogue.action(target), 'count': count,
                'sessions': len(stats.action_sessions[target])} for target, count in stats.actions.most_common()]
    write_csv(folder / 'actions.csv', actions, ['action', 'name', 'count', 'sessions'])
    write_csv(folder / 'pointers.csv', stats.pointers, POINTER_FIELDS)
    has_map = draw_heatmap(plt, folder / 'heatmap.png', screen, stats.pointers)
    lines = [
        f'# {catalogue.page(screen)}', '',
        f'- 묶음: {row["group"]}',
        f'- 도달: 세션 {row["sessions"]}개 ({row["reach"]}), 방문 {row["visits"]}번',
        f'- 머문 시간: 합계 {row["total_s"]}초, 방문당 중앙값 {row["median_s"]}초, {QUICK_EXIT_SECONDS}초 안에 나감 {row["quick_exit"]}',
        f'- 측정을 이 페이지에서 끝낸 세션: {row["last_page_sessions"]}개',
        f'- 탭 {row["taps"]} (반응 없음 {row["dead_taps"]}, {row["dead_rate"]}), 연타 {row["rage"]}번, '
        f'드래그 {row["drags"]}, 취소 {row["cancelled"]}, 스크롤 {row["scrolls"]} / 입력 {dict(stats.kinds) or "-"}',
        f'- 서버 요청 {row["requests"]}번 (실패 {row["failed_requests"]}), 앱 오류 {row["errors"]}번',
        '', '## 들어온 곳', '', *table(['페이지', '횟수'], [(catalogue.page(key), count) for key, count in stats.came_from.most_common(8)]),
        '', '## 나간 곳', '', *table(['페이지', '횟수'], [(catalogue.page(key), count) for key, count in stats.went_to.most_common(8)]),
        '', '## 누른 곳 (컨트롤)', '',
        *table(['컨트롤', '탭', '반응 없음'], [(name, count, stats.dead_elements[name]) for name, count in stats.elements.most_common(15)]),
        '', '## 기능 사용', '',
        *table(['기능', '횟수', '세션'], [(catalogue.action(item['action']), item['count'], item['sessions']) for item in actions]),
        '', '## 서버 요청', '',
        *table(['요청', '횟수', '실패'], [(f'{method} {route}', count, stats.failed_requests[(method, route)])
                                       for (method, route), count in stats.requests.most_common(10)]),
        '', '## 앱 오류', '', *table(['종류', '횟수'], stats.errors.most_common()),
        '', '## 스크롤', '', *table(['축-방향', '횟수'], stats.scrolls.most_common()),
    ]
    if screen == 'diary':
        lines += ['', '## 장별', '', *table(['장', '세션', '도달', '보기', '편집 중 보기', '머문 초', '탭', '반응 없음', '많이 쓴 기능'],
                                           [tuple(item.values()) for item in diary_rows(study)])]
    lines += ['', '## 탭·드래그 위치', '',
              '![heatmap](heatmap.png)' if has_map else '그림 없음 (기록이 없거나 matplotlib 미설치)', '',
              '빨간 점: 반응한 탭, 파란 화살표: 드래그, 검은 X: 반응 없는 탭, 주황 원: 연타', '']
    (folder / 'report.md').write_text('\n'.join(lines), encoding='utf-8')


def write_overview(path, study, rows, catalogue, filters, tables):
    sessions = study.sessions
    durations = [row['duration_s'] for row in sessions if row['duration_s'] != '']
    unregistered = sorted({row['page'] for row in rows if row['group'] == '(미등록)'}
                          | {action for action in study.features if action not in catalogue.actions})
    taps = sum(row['taps'] for row in sessions)
    lines = [
        '# 자유 사용 측정 요약', '',
        f'- 조건: {filters}',
        f'- 세션 {len(sessions)}개, 이벤트 {sum(row["events"] for row in sessions)}개, 기기 {dict(study.devices)}',
        f'- 사용 시간: 중앙값 {statistics.median(durations):.0f}초, 평균 {statistics.mean(durations):.0f}초' if durations else '- 사용 시간 없음',
        f'- 세션당 본 페이지: 중앙값 {statistics.median(row["pages_visited"] for row in sessions):.0f}개, '
        f'다이어리 장: 중앙값 {statistics.median(row["diary_pages_seen"] for row in sessions):.0f}장',
        f'- 탭 {taps}번 중 반응 없음 {sum(row["dead_taps"] for row in sessions)}번 ({ratio(sum(row["dead_taps"] for row in sessions), taps)}), '
        f'연타 {sum(row["rage_taps"] for row in sessions)}번',
        f'- 서버 요청 {sum(row["requests"] for row in sessions)}번 중 실패 {sum(row["failed_requests"] for row in sessions)}번, '
        f'앱 오류 {sum(row["errors"] for row in sessions)}번',
        f'- 저장 불완전 세션 {sum(1 for row in sessions if row["storage_incomplete"])}개',
    ]
    if unregistered:
        lines.append(f'- pages.json 에 없는 이름: {", ".join(unregistered)}')
    header = ['페이지', '도달', '방문', '머문 초', '중앙값 초', '바로 나감', '기능', '탭', '반응 없음', '연타', '요청 실패', '마지막']
    for group in [*catalogue.groups, '(미등록)']:
        chosen = [row for row in rows if row['group'] == group]
        if chosen:
            lines += ['', f'## {group}', '', *table(header, [(
                f'[{row["name"]}](pages/{row["page"]}/report.md)', row['reach'], row['visits'], row['total_s'], row['median_s'],
                row['quick_exit'], row['actions'], row['taps'], row['dead_rate'], row['rage'], row['failed_requests'],
                row['last_page_sessions']) for row in chosen])]
    lines += [
        '', '## 다이어리 장별', '', *table(['장', '세션', '도달', '보기', '편집 중 보기', '머문 초', '탭', '반응 없음', '많이 쓴 기능'],
                                       [tuple(item.values()) for item in tables['diary']]),
        '', '## 작업 성공·실패', '', *table(['작업', '성공', '실패', '취소', '성공률', '세션', '실패 이유'],
                                       [tuple(item.values())[1:] for item in tables['results']]),
        '', '## 서버 요청 (실패 많은 순)', '', *table(['요청', '횟수', '실패', '실패율', '중앙값 ms', '최대 ms', '응답 코드'],
                                              [(f'{item["method"]} {item["route"]}', item['count'], item['failures'], item['failure_rate'],
                                                item['median_ms'], item['max_ms'], item['statuses']) for item in tables['requests'][:15]]),
        '', '## 앱 오류', '', *table(['종류', '횟수', '세션', '화면'],
                                   [(kind, values['count'], len(values['sessions']), ', '.join(f'{key}×{count}' for key, count in values['screens'].most_common(3)))
                                    for kind, values in sorted(study.errors.items(), key=lambda item: -item[1]['count'])]),
        '', '## 단계별 이탈', '', *table(['흐름', '순서', '단계', '세션', '이전 단계 대비', '시작 대비'],
                                     [tuple(item.values()) for item in tables['funnels']]),
        '', '## 처음 도달까지 걸린 시간', '', *table(['목표', '단계', '세션', '도달률', '중앙값 초', '최소', '최대'],
                                            [tuple(item.values()) for item in tables['milestones']]),
        '', '## 기능 발견율 (한 번이라도 쓴 세션 비율)', '', *table(['기능', '세션', '발견율'],
                                                     [(item['name'], item['sessions'], item['discovery']) for item in tables['features']]),
        '', f'## 왔다 갔다 (A→B→A, B에 {BOUNCE_SECONDS}초 미만)', '',
        *table(['A', 'B', '횟수'], [(catalogue.page(a), catalogue.page(b), count) for (a, b), count in study.bounces.most_common(10)]),
        '', '## 휴대폰·PC 비교', '', *table(['페이지', '기기', '세션', '도달', '중앙값 초', '바로 나감', '탭', '반응 없음', '드래그', '드래그 취소'],
                                       [(item['name'], item['device'], item['sessions'], item['reach'], item['median_s'], item['quick_exit'],
                                         item['taps'], item['dead_rate'], item['drags'], item['cancel_rate'])
                                        for item in sorted(tables['devices'], key=lambda item: (item['page'], item['device']))]),
        '', '## 많이 한 페이지 이동 (상위 15)', '',
        *table(['출발', '도착', '횟수'], [(catalogue.page(a), catalogue.page(b), count) for (a, b), count in study.transitions.most_common(15)]),
        '',
    ]
    path.write_text('\n'.join(lines), encoding='utf-8')
    return '\n'.join(lines)


# ================================================================ HTML 보고서

def inline(text):
    text = html.escape(text)
    text = re.sub(r'\[([^\]]+)\]\(pages/([a-z_]+)/report\.md\)', r'<a href="#page-\2">\1</a>', text)
    return re.sub(r'`([^`]+)`', r'<code>\1</code>', text)


def markdown_html(text, folder, anchor=None):
    out, rows = [], []

    def flush():
        if rows:
            head, *body = rows
            out.append('<table><thead><tr>' + ''.join(f'<th>{inline(cell)}</th>' for cell in head) + '</tr></thead><tbody>'
                       + ''.join('<tr>' + ''.join(f'<td>{inline(cell)}</td>' for cell in row) + '</tr>' for row in body)
                       + '</tbody></table>')
            rows.clear()

    for line in text.splitlines():
        if line.startswith('|'):
            cells = [cell.strip() for cell in line.strip('|').split('|')]
            if not all(set(cell) <= {'-'} for cell in cells):
                rows.append(cells)
            continue
        flush()
        image = re.match(r'!\[[^\]]*\]\(([^)]+)\)', line)
        if image and (folder / image.group(1)).exists():
            data = base64.b64encode((folder / image.group(1)).read_bytes()).decode()
            out.append(f'<img alt="heatmap" src="data:image/png;base64,{data}">')
        elif line.startswith('# '):
            out.append(f'<h2 id="{anchor or ""}">{inline(line[2:])}</h2>' if anchor else f'<h1>{inline(line[2:])}</h1>')
        elif line.startswith('## '):
            out.append(f'<h3>{inline(line[3:])}</h3>')
        elif line.startswith('- '):
            out.append(f'<p class="item">{inline(line[2:])}</p>')
        elif line.strip():
            out.append(f'<p>{inline(line)}</p>')
    flush()
    return '\n'.join(out)


def write_html(out, overview, rows):
    sections = [markdown_html(overview, out)]
    for row in rows:
        report = out / 'pages' / row['page'] / 'report.md'
        if report.exists():
            sections.append('<section class="page">' + markdown_html(report.read_text(encoding='utf-8'), report.parent, f'page-{row["page"]}') + '</section>')
    style = ('body{font-family:system-ui,"Malgun Gothic",sans-serif;max-width:1100px;margin:24px auto;padding:0 16px;color:#1f2d36}'
             'table{border-collapse:collapse;margin:8px 0 16px;font-size:13px}th,td{border:1px solid #d5e0e6;padding:4px 8px;text-align:left}'
             'th{background:#eef5f9}p.item{margin:2px 0}section.page{border-top:3px solid #659bb7;margin-top:32px}img{max-width:320px}'
             'code{background:#f1f4f6;padding:1px 4px}')
    (out / 'report.html').write_text(f'<!doctype html><html lang="ko"><meta charset="utf-8"><title>측정 기록 분석</title>'
                                     f'<style>{style}</style><body>{"".join(sections)}</body></html>', encoding='utf-8')


# ================================================================ 실행

def day(text):
    return datetime.fromisoformat(text).replace(tzinfo=timezone.utc)


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument('--api', help='서버 주소 (기본: 배포된 앱의 apiBase)')
    parser.add_argument('--input', help='서버 대신 분석할 .jsonl/.json 파일')
    parser.add_argument('--page', action='append', help='이 페이지만 상세 보고 (여러 번 가능)')
    parser.add_argument('--device', choices=['mobile', 'desktop'], help=f'화면 폭 {MOBILE_WIDTH}px 기준 기기 거르기')
    parser.add_argument('--since', type=day, help='이 날짜(UTC, YYYY-MM-DD) 이후 시작한 세션만')
    parser.add_argument('--until', type=day, help='이 날짜(UTC) 전에 시작한 세션만')
    parser.add_argument('--out', help='결과 폴더 (기본: analysis/results/<시각>)')
    args = parser.parse_args()
    for stream in (sys.stdout, sys.stderr):
        stream.reconfigure(encoding='utf-8')
    catalogue = Catalogue(CATALOGUE)
    stamp = datetime.now(timezone.utc).strftime('%Y%m%dT%H%M%SZ')
    out = Path(args.out) if args.out else HERE / 'results' / stamp
    (out / 'raw').mkdir(parents=True, exist_ok=True)
    if args.input:
        rows = load_file(args.input)
    else:
        print('서버에서 측정 기록을 받는 중…', file=sys.stderr)
        rows = download(args.api.rstrip('/') if args.api else find_api())
    with (out / 'raw' / 'sessions.jsonl').open('w', encoding='utf-8') as raw:
        for row in rows:
            raw.write(json.dumps(row, ensure_ascii=False) + '\n')
    rows = [row for row in rows if keep(row, args)]
    if not rows:
        print(f'조건에 맞는 측정 기록이 없습니다. ({out})')
        return
    study = Study()
    for row in rows:
        add_session(study, row)
    pages = page_rows(study, catalogue)
    tables = {
        'diary': diary_rows(study), 'results': result_rows(study, catalogue), 'requests': request_rows(study),
        'features': feature_rows(study, catalogue), 'milestones': milestone_rows(study, catalogue),
        'funnels': funnel_rows(study, catalogue), 'devices': device_rows(study, catalogue),
    }
    plt = plotter()
    for row in pages:
        if not args.page or row['page'] in args.page:
            write_page(out / 'pages' / row['page'], row['page'], study.pages[row['page']], row, study, catalogue, plt)
    write_csv(out / 'sessions.csv', study.sessions)
    write_csv(out / 'pages.csv', pages)
    for name, items in tables.items():
        write_csv(out / f'{name}.csv', items)
    write_csv(out / 'transitions.csv', [{'from': a, 'to': b, 'count': count} for (a, b), count in study.transitions.most_common()],
              ['from', 'to', 'count'])
    write_csv(out / 'back_and_forth.csv', [{'a': a, 'b': b, 'count': count} for (a, b), count in study.bounces.most_common()],
              ['a', 'b', 'count'])
    write_csv(out / 'actions.csv', [{'page': screen, 'action': target, 'name': catalogue.action(target), 'count': count,
                                     'sessions': len(stats.action_sessions[target])}
                                    for screen, stats in study.pages.items() for target, count in stats.actions.most_common()],
              ['page', 'action', 'name', 'count', 'sessions'])
    write_csv(out / 'elements.csv', [{'page': screen, 'element': name, 'taps': count, 'dead': stats.dead_elements[name]}
                                     for screen, stats in study.pages.items() for name, count in stats.elements.most_common()],
              ['page', 'element', 'taps', 'dead'])
    write_csv(out / 'errors.csv', [{'error_type': kind, 'count': values['count'], 'sessions': len(values['sessions']),
                                    'screens': ' '.join(f'{key}×{count}' for key, count in values['screens'].most_common())}
                                   for kind, values in study.errors.items()], ['error_type', 'count', 'sessions', 'screens'])
    write_csv(out / 'pointers.csv', [point for stats in study.pages.values() for point in stats.pointers], POINTER_FIELDS)
    filters = ', '.join(f'{key}={value}' for key, value in vars(args).items()
                        if value and key in ('page', 'device', 'since', 'until')) or '전체'
    overview = write_overview(out / 'overview.md', study, pages, catalogue, filters, tables)
    write_html(out, overview, pages)
    print(overview)
    if not plt:
        print('matplotlib 이 없어 위치 그림을 건너뛰었습니다: pip install matplotlib')
    print(f'결과: {out}\n브라우저로 보기: {out / "report.html"}')


if __name__ == '__main__':
    main()
