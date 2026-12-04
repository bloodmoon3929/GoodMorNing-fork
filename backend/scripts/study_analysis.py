"""Download the shared free-use measurements and summarise them.

    python backend/scripts/study_analysis.py                 # from the shared server
    python backend/scripts/study_analysis.py --api URL       # another server
    python backend/scripts/study_analysis.py --input FILE    # offline: .jsonl export
                                                             # or browser .json download

The server address is read from the published app's runtime-config.json
unless --api is given. Output goes to data/study-analysis/<time>/ (not in Git):

    sessions.jsonl    raw sessions as received
    sessions.csv      one row per session (length, events, taps, drags, ...)
    screens.csv       visits and time spent per screen
    transitions.csv   screen -> screen moves
    actions.csv       app actions per screen
    pointers.csv      every tap / drag with screen-relative percentages
    heatmaps/*.png    tap and drag-start positions per screen (needs matplotlib)
    summary.md        the headline numbers

Measurements hold screen names, action names, times and percentages of the
screen only: no account, entered text, photo or GPS data.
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

ROOT = Path(__file__).resolve().parents[2]
PAGES_CONFIG = 'https://niraaah.github.io/GoodMorNing/runtime-config.json'
STUDY_PATH = '/api/study/sessions'
PAGE_LIMIT = 50
USER_AGENT = 'goodmorning-study-analysis'


def read_json(url):
    request = urllib.request.Request(url, headers={'User-Agent': USER_AGENT, 'Accept': 'application/json'})
    with urllib.request.urlopen(request, timeout=60) as response:
        return json.load(response)


def find_api():
    api = read_json(PAGES_CONFIG).get('apiBase', '').rstrip('/')
    if not api:
        raise SystemExit('runtime-config.json has no apiBase; pass --api.')
    return api


def download(api):
    rows, cursor = [], None
    while True:
        query = {'limit': PAGE_LIMIT, **({'after': cursor} if cursor else {})}
        page = read_json(f'{api}{STUDY_PATH}?{urllib.parse.urlencode(query)}')
        rows.extend(page['sessions'])
        print(f'  {len(rows)} sessions', file=sys.stderr)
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


def parse_time(text):
    return datetime.fromisoformat(text.replace('Z', '+00:00')) if text else None


def segments(events):
    """Consecutive runs of events on one screen: (screen, start_ms, end_ms)."""
    runs = []
    for event in events:
        at = event.get('t_session_ms', 0)
        if runs and runs[-1][0] == event['screen']:
            runs[-1][2] = at
            continue
        if runs:
            runs[-1][2] = at
        runs.append([event['screen'], at, at])
    return [tuple(run) for run in runs]


def analyse(rows):
    sessions, screen_visits, screen_time, screen_sessions = [], Counter(), defaultdict(float), defaultdict(set)
    transitions, actions, action_sessions, pointers = Counter(), Counter(), defaultdict(set), []
    for row in rows:
        session = row['session']
        sid = session['session_id']
        events = sorted(session.get('events', []), key=lambda event: event['seq'])
        kinds = Counter(event['event'] for event in events)
        gestures = Counter(event.get('data', {}).get('gesture') for event in events if event['event'] == 'pointer')
        pointer_kinds = Counter(event.get('data', {}).get('kind') or 'unknown' for event in events if event['event'] == 'pointer')
        widths = [event['data']['viewport_width'] for event in events if event.get('data', {}).get('viewport_width')]
        runs = segments(events)
        for index, (screen, start, end) in enumerate(runs):
            screen_visits[screen] += 1
            screen_time[screen] += (end - start) / 1000
            screen_sessions[screen].add(sid)
            if index:
                transitions[(runs[index - 1][0], screen)] += 1
        for event in events:
            if event['event'] == 'action':
                key = (event['screen'], event.get('target', ''))
                actions[key] += 1
                action_sessions[key].add(sid)
            if event['event'] == 'pointer':
                data = event.get('data', {})
                pointers.append({
                    'session_id': sid, 'seq': event['seq'], 't_session_ms': event.get('t_session_ms'),
                    'screen': event['screen'], 'gesture': data.get('gesture'), 'kind': data.get('kind'),
                    'x_pct': data.get('x_pct'), 'y_pct': data.get('y_pct'),
                    'end_x_pct': data.get('end_x_pct'), 'end_y_pct': data.get('end_y_pct'),
                    'viewport_width': data.get('viewport_width'), 'viewport_height': data.get('viewport_height'),
                })
        started, ended = parse_time(session.get('started_at')), parse_time(session.get('ended_at'))
        sessions.append({
            'session_id': sid, 'received_at': row.get('received_at'),
            'started_at': session.get('started_at'), 'ended_at': session.get('ended_at'),
            'duration_s': round((ended - started).total_seconds(), 1) if started and ended else '',
            'events': len(events), 'screens_visited': len({run[0] for run in runs}), 'screen_changes': max(len(runs) - 1, 0),
            'actions': kinds['action'], 'taps': gestures['tap'], 'drags': gestures['drag'],
            'cancelled': gestures['cancelled'], 'scrolls': kinds['scroll'], 'resumed': kinds['session_resumed'],
            'main_pointer': pointer_kinds.most_common(1)[0][0] if pointer_kinds else '',
            'viewport_width': int(statistics.median(widths)) if widths else '',
            'storage_incomplete': session.get('storage_incomplete', False),
        })
    screens = [{
        'screen': screen, 'sessions': len(screen_sessions[screen]), 'visits': screen_visits[screen],
        'total_s': round(screen_time[screen], 1), 'mean_per_visit_s': round(screen_time[screen] / screen_visits[screen], 1),
    } for screen in sorted(screen_visits, key=lambda name: -screen_time[name])]
    moves = [{'from': a, 'to': b, 'count': count} for (a, b), count in transitions.most_common()]
    used = [{'screen': screen, 'action': target, 'count': count, 'sessions': len(action_sessions[(screen, target)])}
            for (screen, target), count in actions.most_common()]
    return sessions, screens, moves, used, pointers


def write_csv(path, rows, fields=None):
    fields = fields or (list(rows[0]) if rows else [])
    with path.open('w', encoding='utf-8-sig', newline='') as output:
        writer = csv.DictWriter(output, fieldnames=fields)
        writer.writeheader()
        writer.writerows(rows)


def draw_heatmaps(folder, pointers):
    try:
        import matplotlib
        matplotlib.use('Agg')
        import matplotlib.pyplot as plt
    except ImportError:
        return 'matplotlib이 없어 히트맵을 건너뜀 (pip install matplotlib)'
    folder.mkdir(exist_ok=True)
    by_screen = defaultdict(list)
    for point in pointers:
        if point['x_pct'] is not None and point['gesture'] in ('tap', 'drag'):
            by_screen[point['screen']].append(point)
    for screen, points in by_screen.items():
        figure, axis = plt.subplots(figsize=(4, 7))
        for gesture, colour in (('tap', '#d1495b'), ('drag', '#2e86ab')):
            chosen = [point for point in points if point['gesture'] == gesture]
            axis.scatter([point['x_pct'] for point in chosen], [point['y_pct'] for point in chosen],
                         s=18, alpha=0.35, c=colour, label=f'{gesture} ({len(chosen)})')
        axis.set_xlim(0, 100)
        axis.set_ylim(100, 0)
        axis.set_title(screen)
        axis.set_xlabel('x % of screen')
        axis.set_ylabel('y % of screen')
        axis.legend(loc='lower right', fontsize=8)
        figure.tight_layout()
        figure.savefig(folder / f'{screen}.png', dpi=120)
        plt.close(figure)
    return f'히트맵 {len(by_screen)}개'


def write_summary(path, sessions, screens, moves, used, heatmap_note):
    durations = [row['duration_s'] for row in sessions if row['duration_s'] != '']
    lines = [
        '# 자유 사용 측정 요약', '',
        f'- 세션 {len(sessions)}개, 이벤트 {sum(row["events"] for row in sessions)}개',
        f'- 사용 시간 중앙값 {statistics.median(durations):.0f}초, 평균 {statistics.mean(durations):.0f}초' if durations else '- 사용 시간 없음',
        f'- 입력 방식: {dict(Counter(row["main_pointer"] or "없음" for row in sessions))}',
        f'- 저장 불완전 세션 {sum(1 for row in sessions if row["storage_incomplete"])}개',
        f'- {heatmap_note}', '',
        '## 화면별 머문 시간 (상위 10)', '', '| 화면 | 세션 | 방문 | 총 초 | 방문당 초 |', '|---|---|---|---|---|',
        *[f'| {row["screen"]} | {row["sessions"]} | {row["visits"]} | {row["total_s"]} | {row["mean_per_visit_s"]} |' for row in screens[:10]],
        '', '## 많이 쓴 기능 (상위 15)', '', '| 화면 | 기능 | 횟수 | 세션 |', '|---|---|---|---|',
        *[f'| {row["screen"]} | {row["action"]} | {row["count"]} | {row["sessions"]} |' for row in used[:15]],
        '', '## 화면 이동 (상위 10)', '', '| 출발 | 도착 | 횟수 |', '|---|---|---|',
        *[f'| {row["from"]} | {row["to"]} | {row["count"]} |' for row in moves[:10]], '',
    ]
    path.write_text('\n'.join(lines), encoding='utf-8')
    return '\n'.join(lines)


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument('--api', help='server address (default: apiBase of the published app)')
    parser.add_argument('--input', help='analyse a local .jsonl/.json file instead of downloading')
    parser.add_argument('--out', help='output folder (default: data/study-analysis/<time>)')
    args = parser.parse_args()
    for stream in (sys.stdout, sys.stderr):
        stream.reconfigure(encoding='utf-8')
    stamp = datetime.now(timezone.utc).strftime('%Y%m%dT%H%M%SZ')
    out = Path(args.out) if args.out else ROOT / 'data' / 'study-analysis' / stamp
    out.mkdir(parents=True, exist_ok=True)
    if args.input:
        rows = load_file(args.input)
    else:
        print('서버에서 측정 기록을 받는 중…', file=sys.stderr)
        rows = download(args.api.rstrip('/') if args.api else find_api())
    with (out / 'sessions.jsonl').open('w', encoding='utf-8') as raw:
        for row in rows:
            raw.write(json.dumps(row, ensure_ascii=False) + '\n')
    if not rows:
        print(f'측정 기록이 없습니다. ({out})')
        return
    sessions, screens, moves, used, pointers = analyse(rows)
    write_csv(out / 'sessions.csv', sessions)
    write_csv(out / 'screens.csv', screens)
    write_csv(out / 'transitions.csv', moves, ['from', 'to', 'count'])
    write_csv(out / 'actions.csv', used, ['screen', 'action', 'count', 'sessions'])
    write_csv(out / 'pointers.csv', pointers, ['session_id', 'seq', 't_session_ms', 'screen', 'gesture', 'kind', 'x_pct', 'y_pct',
                                               'end_x_pct', 'end_y_pct', 'viewport_width', 'viewport_height'])
    note = draw_heatmaps(out / 'heatmaps', pointers)
    print(write_summary(out / 'summary.md', sessions, screens, moves, used, note))
    print(f'결과: {out}')


if __name__ == '__main__':
    main()
