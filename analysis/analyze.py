"""자유 사용 측정 기록을 받아 페이지(화면)별로 분석합니다.

    python analysis/analyze.py                       공유 서버에서 받아 전체 분석
    python analysis/analyze.py --page diary          다이어리 화면만
    python analysis/analyze.py --device mobile       휴대폰 폭(600px 미만) 세션만
    python analysis/analyze.py --since 2026-12-05    이 날짜(UTC) 이후 시작한 세션만
    python analysis/analyze.py --input 파일          서버 대신 파일 분석
                                                     (.jsonl 내보내기, 브라우저에서 받은 .json)
    python analysis/analyze.py --api 주소            다른 서버

화면·기능의 한글 이름과 묶음은 analysis/pages.json 에서 관리합니다.
결과는 analysis/results/<시각>/ 에 저장합니다 (Git에 올리지 않음).

    overview.md                     전체 요약과 묶음별 페이지 표
    pages.csv                       페이지마다 한 줄 (도달률, 머문 시간, 바로 나감, 기능, 탭·드래그)
    pages/<화면>/report.md          그 페이지의 상세 (들어온 곳, 나간 곳, 기능, 제스처)
    pages/<화면>/heatmap.png        그 페이지의 탭·드래그 위치 (matplotlib 필요)
    pages/<화면>/actions.csv, pointers.csv
    sessions.csv, transitions.csv, actions.csv, pointers.csv, raw/sessions.jsonl

측정 기록에는 화면·기능 이름, 시각, 화면 대비 % 좌표, 스크롤 방향만 있고
계정·입력한 글·사진·GPS는 없습니다.
"""
import argparse
import csv
import json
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
MOBILE_WIDTH = 600          # px: 이보다 좁으면 휴대폰으로 봄
QUICK_EXIT_SECONDS = 3      # 이보다 짧게 머물면 "바로 나감"
SESSION_END = '(측정 종료)'
SESSION_START = '(측정 시작)'


# ---------------------------------------------------------------- 불러오기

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


def load_catalogue():
    catalogue = json.loads(CATALOGUE.read_text(encoding='utf-8'))
    return catalogue.get('pages', {}), catalogue.get('actions', {}), catalogue.get('groups', [])


# ---------------------------------------------------------------- 고르기

def parse_time(text):
    return datetime.fromisoformat(text.replace('Z', '+00:00')) if text else None


def session_width(session):
    widths = [event['data']['viewport_width'] for event in session.get('events', [])
              if (event.get('data') or {}).get('viewport_width')]
    return int(statistics.median(widths)) if widths else None


def keep(row, args):
    session = row['session']
    started = parse_time(session.get('started_at'))
    if args.since and (not started or started < args.since):
        return False
    if args.until and (not started or started >= args.until):
        return False
    if args.device:
        width = session_width(session)
        if width is None or (width < MOBILE_WIDTH) != (args.device == 'mobile'):
            return False
    return True


# ---------------------------------------------------------------- 분석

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


def analyse(rows):
    pages = defaultdict(PageStats)
    sessions, transitions = [], Counter()
    for row in rows:
        session = row['session']
        sid = session['session_id']
        events = sorted(session.get('events', []), key=lambda event: event['seq'])
        runs = visits_of(events)
        for index, (screen, start, end) in enumerate(runs):
            stats = pages[screen]
            stats.sessions.add(sid)
            stats.visits += 1
            stats.seconds.append((end - start) / 1000)
            previous = runs[index - 1][0] if index else SESSION_START
            following = runs[index + 1][0] if index + 1 < len(runs) else SESSION_END
            stats.came_from[previous] += 1
            stats.went_to[following] += 1
            if index:
                transitions[(previous, screen)] += 1
        if runs:
            pages[runs[-1][0]].last_screen += 1
        counts = Counter()
        for event in events:
            stats = pages[event['screen']]
            data = event.get('data') or {}
            counts[event['event']] += 1
            if event['event'] == 'action':
                stats.actions[event.get('target', '')] += 1
                stats.action_sessions[event.get('target', '')].add(sid)
            if event['event'] == 'scroll':
                stats.scrolls[f"{data.get('axis', '?')}-{data.get('direction', '?')}"] += 1
            if event['event'] == 'pointer':
                gesture = data.get('gesture') or 'unknown'
                counts[gesture] += 1
                stats.gestures[gesture] += 1
                stats.kinds[data.get('kind') or 'unknown'] += 1
                stats.pointers.append({
                    'session_id': sid, 'seq': event['seq'], 't_session_ms': event.get('t_session_ms'),
                    'screen': event['screen'], 'gesture': gesture, 'kind': data.get('kind'),
                    'x_pct': data.get('x_pct'), 'y_pct': data.get('y_pct'),
                    'end_x_pct': data.get('end_x_pct'), 'end_y_pct': data.get('end_y_pct'),
                    'viewport_width': data.get('viewport_width'), 'viewport_height': data.get('viewport_height'),
                })
        started, ended = parse_time(session.get('started_at')), parse_time(session.get('ended_at'))
        width = session_width(session)
        sessions.append({
            'session_id': sid, 'received_at': row.get('received_at'),
            'started_at': session.get('started_at'), 'ended_at': session.get('ended_at'),
            'duration_s': round((ended - started).total_seconds(), 1) if started and ended else '',
            'device': '' if width is None else ('mobile' if width < MOBILE_WIDTH else 'desktop'),
            'viewport_width': width or '',
            'events': len(events), 'pages_visited': len({run[0] for run in runs}), 'page_changes': max(len(runs) - 1, 0),
            'last_page': runs[-1][0] if runs else '',
            'actions': counts['action'], 'taps': counts['tap'], 'drags': counts['drag'],
            'cancelled': counts['cancelled'], 'scrolls': counts['scroll'], 'resumed': counts['session_resumed'],
            'storage_incomplete': session.get('storage_incomplete', False),
        })
    return sessions, pages, transitions


# ---------------------------------------------------------------- 쓰기

def label(names, key):
    entry = names.get(key)
    if isinstance(entry, dict):
        return entry.get('name', key)
    return entry or ('' if key.startswith('(') else f'{key} (미등록)')


def named(names, key):
    text = label(names, key)
    if not text or text.startswith(key):
        return text or key
    return f'{text} ({key})'


def ratio(part, whole):
    return f'{100 * part / whole:.0f}%' if whole else '-'


def page_row(screen, stats, total_sessions, page_names):
    seconds = stats.seconds
    quick = sum(1 for value in seconds if value < QUICK_EXIT_SECONDS)
    entry = page_names.get(screen) or {}
    return {
        'page': screen, 'name': label(page_names, screen), 'group': entry.get('group', '(미등록)'),
        'sessions': len(stats.sessions), 'reach': ratio(len(stats.sessions), total_sessions),
        'visits': stats.visits, 'total_s': round(sum(seconds), 1),
        'median_s': round(statistics.median(seconds), 1) if seconds else 0,
        'quick_exit': ratio(quick, len(seconds)), 'last_page_sessions': stats.last_screen,
        'actions': sum(stats.actions.values()), 'taps': stats.gestures['tap'], 'drags': stats.gestures['drag'],
        'cancelled': stats.gestures['cancelled'], 'scrolls': sum(stats.scrolls.values()),
        'top_from': stats.came_from.most_common(1)[0][0] if stats.came_from else '',
        'top_to': stats.went_to.most_common(1)[0][0] if stats.went_to else '',
    }


def write_csv(path, rows, fields=None):
    fields = fields or (list(rows[0]) if rows else [])
    with path.open('w', encoding='utf-8-sig', newline='') as output:
        writer = csv.DictWriter(output, fieldnames=fields)
        writer.writeheader()
        writer.writerows(rows)


POINTER_FIELDS = ['session_id', 'seq', 't_session_ms', 'screen', 'gesture', 'kind', 'x_pct', 'y_pct',
                  'end_x_pct', 'end_y_pct', 'viewport_width', 'viewport_height']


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
    for gesture, colour in (('tap', '#d1495b'), ('drag', '#2e86ab')):
        chosen = [point for point in points if point['gesture'] == gesture]
        axis.scatter([point['x_pct'] for point in chosen], [point['y_pct'] for point in chosen],
                     s=18, alpha=0.35, c=colour, label=f'{gesture} ({len(chosen)})')
        for point in chosen:
            if point['end_x_pct'] is not None:
                axis.annotate('', xy=(point['end_x_pct'], point['end_y_pct']), xytext=(point['x_pct'], point['y_pct']),
                              arrowprops={'arrowstyle': '->', 'color': colour, 'alpha': 0.25, 'lw': 0.8})
    axis.set_xlim(0, 100)
    axis.set_ylim(100, 0)
    axis.set_title(title)
    axis.set_xlabel('x % of screen')
    axis.set_ylabel('y % of screen')
    axis.legend(loc='lower right', fontsize=8)
    figure.tight_layout()
    figure.savefig(path, dpi=120)
    plt.close(figure)
    return True


def table(header, rows):
    return [f'| {" | ".join(header)} |', f'|{"---|" * len(header)}', *[f'| {" | ".join(str(cell) for cell in row)} |' for row in rows]]


def write_page(folder, screen, stats, row, page_names, action_names, plt):
    folder.mkdir(parents=True, exist_ok=True)
    actions = [{'action': target, 'name': label(action_names, target), 'count': count,
                'sessions': len(stats.action_sessions[target])} for target, count in stats.actions.most_common()]
    write_csv(folder / 'actions.csv', actions, ['action', 'name', 'count', 'sessions'])
    write_csv(folder / 'pointers.csv', stats.pointers, POINTER_FIELDS)
    has_map = draw_heatmap(plt, folder / 'heatmap.png', screen, stats.pointers)
    lines = [
        f'# {named(page_names, screen)}', '',
        f'- 묶음: {row["group"]}',
        f'- 도달: 세션 {row["sessions"]}개 ({row["reach"]}), 방문 {row["visits"]}번',
        f'- 머문 시간: 합계 {row["total_s"]}초, 방문당 중앙값 {row["median_s"]}초, {QUICK_EXIT_SECONDS}초 안에 나감 {row["quick_exit"]}',
        f'- 측정을 이 페이지에서 끝낸 세션: {row["last_page_sessions"]}개',
        f'- 제스처: 탭 {row["taps"]}, 드래그 {row["drags"]}, 취소 {row["cancelled"]}, 스크롤 {row["scrolls"]}'
        f' / 입력 {dict(stats.kinds) or "-"}',
        '', '## 들어온 곳', '', *table(['페이지', '횟수'], [(named(page_names, key), count) for key, count in stats.came_from.most_common(8)]),
        '', '## 나간 곳', '', *table(['페이지', '횟수'], [(named(page_names, key), count) for key, count in stats.went_to.most_common(8)]),
        '', '## 기능 사용', '',
        *(table(['기능', '횟수', '세션'], [(named(action_names, item['action']), item['count'], item['sessions']) for item in actions])
          if actions else ['기록된 기능 사용이 없습니다.']),
        '', '## 스크롤', '', *(table(['축-방향', '횟수'], stats.scrolls.most_common()) if stats.scrolls else ['없음']),
        '', '## 탭·드래그 위치', '', '![heatmap](heatmap.png)' if has_map else '그림 없음 (기록이 없거나 matplotlib 미설치)', '',
    ]
    (folder / 'report.md').write_text('\n'.join(lines), encoding='utf-8')


def write_overview(path, sessions, rows, groups, transitions, page_names, filters):
    durations = [row['duration_s'] for row in sessions if row['duration_s'] != '']
    devices = Counter(row['device'] or '알 수 없음' for row in sessions)
    unregistered = [row['page'] for row in rows if row['group'] == '(미등록)']
    lines = [
        '# 자유 사용 측정 요약', '',
        f'- 조건: {filters}',
        f'- 세션 {len(sessions)}개, 이벤트 {sum(row["events"] for row in sessions)}개, 기기 {dict(devices)}',
        f'- 사용 시간: 중앙값 {statistics.median(durations):.0f}초, 평균 {statistics.mean(durations):.0f}초' if durations else '- 사용 시간 없음',
        f'- 세션당 본 페이지: 중앙값 {statistics.median(row["pages_visited"] for row in sessions):.0f}개',
        f'- 저장 불완전 세션 {sum(1 for row in sessions if row["storage_incomplete"])}개',
    ]
    if unregistered:
        lines.append(f'- pages.json 에 없는 페이지: {", ".join(unregistered)}')
    header = ['페이지', '도달', '방문', '머문 초', '중앙값 초', '바로 나감', '기능', '탭', '드래그', '마지막 페이지']
    for group in [*groups, '(미등록)']:
        chosen = [row for row in rows if row['group'] == group]
        if not chosen:
            continue
        lines += ['', f'## {group}', '', *table(header, [(
            f'[{row["name"]}](pages/{row["page"]}/report.md)', row['reach'], row['visits'], row['total_s'], row['median_s'],
            row['quick_exit'], row['actions'], row['taps'], row['drags'], row['last_page_sessions'],
        ) for row in chosen])]
    lines += ['', '## 많이 한 페이지 이동 (상위 15)', '',
              *table(['출발', '도착', '횟수'], [(named(page_names, a), named(page_names, b), count) for (a, b), count in transitions.most_common(15)]), '']
    path.write_text('\n'.join(lines), encoding='utf-8')
    return '\n'.join(lines)


# ---------------------------------------------------------------- 실행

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
    page_names, action_names, groups = load_catalogue()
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
    sessions, pages, transitions = analyse(rows)
    page_rows = sorted((page_row(screen, stats, len(sessions), page_names) for screen, stats in pages.items()),
                       key=lambda row: -row['total_s'])
    plt = plotter()
    for row in page_rows:
        if not args.page or row['page'] in args.page:
            write_page(out / 'pages' / row['page'], row['page'], pages[row['page']], row, page_names, action_names, plt)
    write_csv(out / 'sessions.csv', sessions)
    write_csv(out / 'pages.csv', page_rows)
    write_csv(out / 'transitions.csv', [{'from': a, 'to': b, 'count': count} for (a, b), count in transitions.most_common()],
              ['from', 'to', 'count'])
    write_csv(out / 'actions.csv', [{'page': screen, 'action': target, 'name': label(action_names, target), 'count': count,
                                     'sessions': len(stats.action_sessions[target])}
                                    for screen, stats in pages.items() for target, count in stats.actions.most_common()],
              ['page', 'action', 'name', 'count', 'sessions'])
    write_csv(out / 'pointers.csv', [point for stats in pages.values() for point in stats.pointers], POINTER_FIELDS)
    filters = ', '.join(f'{key}={value}' for key, value in vars(args).items()
                        if value and key in ('page', 'device', 'since', 'until')) or '전체'
    print(write_overview(out / 'overview.md', sessions, page_rows, groups, transitions, page_names, filters))
    if not plt:
        print('matplotlib 이 없어 위치 그림을 건너뛰었습니다: pip install matplotlib')
    print(f'결과: {out}')


if __name__ == '__main__':
    main()
