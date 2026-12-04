import 'dart:convert';
import 'dart:js_interop';
import 'dart:math';

import 'package:material_ui/material_ui.dart';
import 'package:web/web.dart' as web;

import '../studio_dialog.dart';

/// One free-use study session per tab. Each event is saved individually so
/// navigating away or reloading does not discard a buffered interaction.
class StudySession extends ChangeNotifier {
  StudySession._() {
    try {
      final previous = web.window.sessionStorage.getItem(_tabKey);
      if (previous != null) {
        final saved = _storage.getItem(previous);
        if (saved != null) {
          _session = jsonDecode(saved) as Map<String, dynamic>;
          _seq = _events(previous).length;
          if (active) {
            _storageFailed = _session!['storage_incomplete'] == true;
            _listenToPointers(true);
            _record('session_resumed');
          }
        }
      }
    } catch (_) {
      _session = null;
      _storageFailed = true;
    }
  }

  static final instance = StudySession._();
  static const _tabKey = 'gm-study-current-v1';
  static const _prefix = 'gm-study-v1:';
  static const tabs = ['safe', 'treasure_box', 'diary', 'browse'];
  static const root = 'studio';
  final _routes = <Route<dynamic>>[];
  final _pointers = <int, Offset>{};
  final _navigation = _StudyNavigation();
  Map<String, dynamic>? _session;
  int _seq = 0;
  bool _storageFailed = false;
  String _tab = tabs.first;
  String? _reportedScreen;

  NavigatorObserver get navigation => _navigation;
  web.Storage get _storage => web.window.localStorage;
  String get _key => '$_prefix${_session!['session_id']}';
  bool get active => _session != null && _session!['ended_at'] == null;
  bool get storageFailed => _storageFailed;

  String get screen {
    if (_routes.isEmpty) return _tab;
    final name = _routes.last.settings.name;
    return name == null || name == '/' || name == root
        ? (_routes.length == 1 ? _tab : 'dialog')
        : name;
  }

  void selectTab(int tab) {
    _tab = tabs[tab];
    _screenChanged();
  }

  void _screenChanged() {
    if (_reportedScreen == screen) return;
    final from = _reportedScreen;
    _reportedScreen = screen;
    _record('screen_view', data: {'from': ?from});
  }

  void start() {
    if (active) return;
    final now = DateTime.now().toUtc();
    final id =
        '${now.millisecondsSinceEpoch}-${Random.secure().nextInt(1 << 30)}';
    _session = {
      'schema_version': 1,
      'session_id': id,
      'started_at': now.toIso8601String(),
      'ended_at': null,
    };
    _seq = 0;
    _storageFailed = false;
    _pointers.clear();
    _lastScroll = null;
    try {
      _storage.setItem(_key, jsonEncode(_session));
      web.window.sessionStorage.setItem(_tabKey, _key);
      _listenToPointers(true);
      _record('session_start');
      _reportedScreen = null;
      _screenChanged();
    } catch (_) {
      _session = null;
      _storageFailed = true;
    }
    notifyListeners();
  }

  void stop() {
    if (!active) return;
    _record('session_end');
    _listenToPointers(false);
    _session!['ended_at'] = DateTime.now().toUtc().toIso8601String();
    _session!['storage_incomplete'] = _storageFailed;
    _pointers.clear();
    try {
      _storage.setItem(_key, jsonEncode(_session));
    } catch (_) {
      _storageFailed = true;
    }
    notifyListeners();
  }

  /// Targets are fixed code identifiers, never values entered by participants.
  void action(String target) => _record('action', target: target);

  void _record(String event, {String? target, Map<String, Object?>? data}) {
    if (!active || _storageFailed) return;
    final now = DateTime.now().toUtc();
    final seq = _seq + 1;
    final row = {
      'seq': seq,
      'ts': now.toIso8601String(),
      't_session_ms': now
          .difference(DateTime.parse(_session!['started_at']))
          .inMilliseconds
          .clamp(0, 9007199254740991),
      'screen': screen,
      'event': event,
      'target': ?target,
      'data': ?data,
    };
    try {
      _storage.setItem('$_key:$seq', jsonEncode(row));
      _seq = seq;
    } catch (_) {
      _storageFailed = true;
      notifyListeners();
    }
  }

  List<Object?> _events(String key) {
    final rows = <Object?>[];
    for (var seq = 1; ; seq++) {
      final raw = _storage.getItem('$key:$seq');
      if (raw == null) return rows;
      rows.add(jsonDecode(raw));
    }
  }

  List<Map<String, dynamic>> savedSessions() {
    final records = <Map<String, dynamic>>[];
    for (var i = 0; i < _storage.length; i++) {
      final key = _storage.key(i);
      if (key == null ||
          !key.startsWith(_prefix) ||
          key.indexOf(':', _prefix.length) >= 0) {
        continue;
      }
      final value = _storage.getItem(key);
      if (value != null) records.add(jsonDecode(value) as Map<String, dynamic>);
    }
    return records.reversed.toList()..sort(
      (a, b) =>
          (b['started_at'] as String).compareTo(a['started_at'] as String),
    );
  }

  void export(Map<String, dynamic> record) {
    final id = record['session_id'];
    final contents = jsonEncode({
      ...record,
      'storage_incomplete':
          record['storage_incomplete'] == true ||
          (id == _session?['session_id'] && _storageFailed),
      'events': _events('$_prefix$id'),
    });
    final blob = web.Blob(
      [contents.toJS].toJS,
      web.BlobPropertyBag(type: 'application/json'),
    );
    final url = web.URL.createObjectURL(blob);
    final link = web.HTMLAnchorElement()
      ..href = url
      ..download = 'goodmorning-study-$id.json';
    web.document.body?.append(link);
    link.click();
    link.remove();
    Future<void>.delayed(const Duration(seconds: 1), () {
      web.URL.revokeObjectURL(url);
    });
  }

  // Capture at the document so Flutter's accessibility layer and its
  // gesture recognizers cannot consume the original device event first.
  late final _pointerListener = ((web.Event event) {
    _pointer(event as web.PointerEvent);
  }).toJS;
  late final _wheelListener = ((web.Event event) {
    _wheel(event as web.WheelEvent);
  }).toJS;

  void _listenToPointers(bool listen) {
    final document = web.document;
    for (final name in ['pointerdown', 'pointerup', 'pointercancel']) {
      if (listen) {
        document.addEventListener(name, _pointerListener, true.toJS);
      } else {
        document.removeEventListener(name, _pointerListener, true.toJS);
      }
    }
    if (listen) {
      document.addEventListener(
        'wheel',
        _wheelListener,
        web.AddEventListenerOptions(capture: true, passive: true),
      );
    } else {
      document.removeEventListener('wheel', _wheelListener, true.toJS);
    }
  }

  Size get _viewport =>
      Size(web.window.innerWidth.toDouble(), web.window.innerHeight.toDouble());

  void _pointer(web.PointerEvent event) {
    if (!active || _storageFailed) return;
    final point = Offset(event.clientX.toDouble(), event.clientY.toDouble());
    if (event.type == 'pointerdown') {
      _pointers[event.pointerId] = point;
      return;
    }
    final start = _pointers.remove(event.pointerId);
    final viewport = _viewport;
    if (start == null || viewport.isEmpty) return;
    final cancelled = event.type == 'pointercancel';
    final drag = !cancelled && (point - start).distance >= 12;
    _record(
      'pointer',
      data: {
        'kind': event.pointerType,
        'gesture': cancelled ? 'cancelled' : (drag ? 'drag' : 'tap'),
        ..._coordinates(start, viewport),
        if (drag) ..._coordinates(point, viewport, prefix: 'end_'),
        'viewport_width': viewport.width.round(),
        'viewport_height': viewport.height.round(),
      },
    );
  }

  void _wheel(web.WheelEvent event) {
    final viewport = _viewport;
    if (!active || _storageFailed || viewport.isEmpty) return;
    final now = DateTime.now();
    if (_lastScroll != null &&
        now.difference(_lastScroll!) < const Duration(milliseconds: 500)) {
      return;
    }
    _lastScroll = now;
    final horizontal = event.deltaX.abs() > event.deltaY.abs();
    _record(
      'scroll',
      data: {
        ..._coordinates(
          Offset(event.clientX.toDouble(), event.clientY.toDouble()),
          viewport,
        ),
        'axis': horizontal ? 'x' : 'y',
        'direction': (horizontal ? event.deltaX : event.deltaY) < 0
            ? 'backward'
            : 'forward',
      },
    );
  }

  DateTime? _lastScroll;

  Map<String, int> _coordinates(
    Offset position,
    Size viewport, {
    String prefix = '',
  }) => {
    '${prefix}x_pct': (100 * position.dx / viewport.width).round().clamp(
      0,
      100,
    ),
    '${prefix}y_pct': (100 * position.dy / viewport.height).round().clamp(
      0,
      100,
    ),
  };
}

class _StudyNavigation extends NavigatorObserver {
  StudySession get _study => StudySession.instance;

  @override
  void didPush(Route<dynamic> route, Route<dynamic>? previousRoute) {
    _study._routes.add(route);
    _study._screenChanged();
  }

  @override
  void didPop(Route<dynamic> route, Route<dynamic>? previousRoute) =>
      didRemove(route, previousRoute);

  @override
  void didRemove(Route<dynamic> route, Route<dynamic>? previousRoute) {
    _study._routes.remove(route);
    _study._screenChanged();
  }

  @override
  void didReplace({Route<dynamic>? newRoute, Route<dynamic>? oldRoute}) {
    if (oldRoute == null) return;
    final index = _study._routes.indexOf(oldRoute);
    if (index < 0 || newRoute == null) return;
    _study._routes[index] = newRoute;
    _study._screenChanged();
  }
}

class StudyControl extends StatelessWidget {
  const StudyControl({super.key});

  Future<void> _confirmStart(BuildContext context, StudySession study) async {
    await showStudioDialog<void>(
      context: context,
      screen: 'study_consent',
      builder: (dialog) => AlertDialog(
        title: const Text('사용 측정 시작'),
        content: const Text(
          '시작을 누르면 방문 화면, 사용한 기능, 터치 위치와 시간이 이 브라우저에 저장돼요. '
          '자유롭게 사용한 뒤 언제든 측정을 끝내고 기록을 내려받을 수 있어요.',
        ),
        actions: [
          TextButton(
            onPressed: () => Navigator.pop(dialog),
            child: const Text('취소'),
          ),
          FilledButton(
            onPressed: () {
              Navigator.pop(dialog);
              study.start();
            },
            child: const Text('측정 시작'),
          ),
        ],
      ),
    );
  }

  Future<void> _showRecords(BuildContext context, StudySession study) async {
    try {
      final records = study.savedSessions();
      await showStudioDialog<void>(
        context: context,
        screen: 'study_records',
        builder: (dialog) => SimpleDialog(
          title: const Text('측정 기록'),
          children: [
            if (records.isEmpty)
              const Padding(
                padding: EdgeInsets.all(24),
                child: Text('저장된 측정 기록이 없어요.'),
              ),
            for (final record in records)
              SimpleDialogOption(
                onPressed: () => study.export(record),
                child: Row(
                  mainAxisSize: MainAxisSize.min,
                  children: [
                    const Icon(Icons.download_outlined, size: 19),
                    const SizedBox(width: 8),
                    Flexible(
                      child: Text(
                        '${DateTime.parse(record['started_at']).toLocal().toString().substring(0, 19)}'
                        '${record['ended_at'] == null ? ' · 종료 전' : ''}',
                      ),
                    ),
                  ],
                ),
              ),
          ],
        ),
      );
    } catch (_) {
      if (context.mounted) {
        ScaffoldMessenger.of(
          context,
        ).showSnackBar(const SnackBar(content: Text('측정 기록을 열지 못했어요.')));
      }
    }
  }

  @override
  Widget build(BuildContext context) {
    final study = StudySession.instance;
    return ListenableBuilder(
      listenable: study,
      builder: (context, _) => Row(
        mainAxisSize: MainAxisSize.min,
        children: [
          if (study.storageFailed)
            const Tooltip(
              message: '측정 기록을 저장하지 못했어요. 브라우저 저장 공간을 확인해 주세요.',
              child: Icon(Icons.warning_amber, color: Colors.deepOrange),
            ),
          if (!study.active)
            IconButton(
              tooltip: '측정 기록',
              visualDensity: VisualDensity.compact,
              onPressed: () => _showRecords(context, study),
              icon: const Icon(Icons.download_outlined, size: 19),
            ),
          TextButton(
            style: TextButton.styleFrom(
              minimumSize: const Size(0, 44),
              padding: const EdgeInsets.symmetric(horizontal: 6),
            ),
            onPressed: study.active
                ? study.stop
                : () => _confirmStart(context, study),
            child: Text(study.active ? '측정 종료' : '측정 시작'),
          ),
        ],
      ),
    );
  }
}
