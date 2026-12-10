import 'dart:async';
import 'dart:convert';
import 'dart:js_interop';
import 'dart:math';
import 'dart:ui' show CheckedState, Tristate;

import 'package:flutter/rendering.dart';
import 'package:material_ui/material_ui.dart';
import 'package:web/web.dart' as web;

import '../api.dart';
import '../studio_dialog.dart';
import 'study_labels.g.dart';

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
            _keepSemantics(true);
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
  static String get _tabKey =>
      Api.localEvaluation ? 'gm-study-local-current-v1' : 'gm-study-current-v1';
  static String get _prefix =>
      Api.localEvaluation ? 'gm-study-local-v1:' : 'gm-study-v1:';
  static const tabs = ['safe', 'treasure_box', 'diary', 'browse'];
  static const root = 'studio';
  final _routes = <Route<dynamic>>[];
  final _pointers = <int, Offset>{};
  final _navigation = _StudyNavigation();
  final _uploads = <String, String>{};
  Map<String, dynamic>? _session;
  int _seq = 0;
  bool _storageFailed = false;
  String _tab = tabs.first;
  String? _reportedScreen;
  SemanticsHandle? _semantics;

  /// The diary page on screen (1 = first page), null when no page is open.
  int? _page;
  int? _pageCount;
  bool _editing = false;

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
      'server_consent': !Api.demo,
    };
    _seq = 0;
    _storageFailed = false;
    _pointers.clear();
    _lastScroll = null;
    try {
      _storage.setItem(_key, jsonEncode(_session));
      web.window.sessionStorage.setItem(_tabKey, _key);
      _listenToPointers(true);
      _keepSemantics(true);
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
    _keepSemantics(false);
    _session!['ended_at'] = DateTime.now().toUtc().toIso8601String();
    _session!['storage_incomplete'] = _storageFailed;
    _pointers.clear();
    try {
      _storage.setItem(_key, jsonEncode(_session));
    } catch (_) {
      _storageFailed = true;
    }
    notifyListeners();
    unawaited(saveToServer(Map.of(_session!)));
  }

  bool canUpload(Map<String, dynamic> record) =>
      !Api.demo &&
      record['server_consent'] == true &&
      record['ended_at'] != null;

  String? serverStatus(Map<String, dynamic> record) {
    if (!canUpload(record)) return null;
    if (record['server_saved'] == true) return '서버 저장 완료';
    return _uploads[record['session_id']] ?? '브라우저에 저장됨';
  }

  Future<void> saveToServer(Map<String, dynamic> record) async {
    if (!canUpload(record) || record['server_saved'] == true) return;
    final id = record['session_id'] as String;
    if (_uploads[id] == '서버에 저장 중') return;
    _uploads[id] = '서버에 저장 중';
    notifyListeners();
    try {
      final response = await Api.put(
        '/api/study/sessions',
        _exportData(record),
      );
      if (response is! Map || response['saved'] != true) {
        throw StateError('Server acknowledgement is missing');
      }
      record['server_saved'] = true;
      if (_session?['session_id'] == id) _session!['server_saved'] = true;
      _uploads[id] = '서버 저장 완료';
      _storage.setItem('$_prefix$id', jsonEncode(record));
    } catch (_) {
      if (record['server_saved'] != true) {
        _uploads[id] = '서버 저장 실패 · 다시 시도 가능';
      }
    }
    notifyListeners();
  }

  /// Targets are fixed code identifiers, never values entered by participants.
  void action(String target) => _record('action', target: target);

  /// How a task ended: [task] is a fixed code, [reason] a fixed code too.
  void result(String task, bool success, {String? reason}) => _record(
    'result',
    target: task,
    data: {'result': success ? 'success' : 'failure', 'reason': ?reason},
  );

  /// One server request: method, route with ids replaced by `:id`, status
  /// (0 when no response arrived) and time taken.
  void request(String method, String path, int status, Duration took) {
    if (path.startsWith('/api/study/')) return;
    _record(
      'api',
      data: {
        'method': method,
        'route': studyRoute(path),
        'status': status,
        'duration_ms': took.inMilliseconds.clamp(0, 600000),
        'result': status >= 200 && status < 400 ? 'success' : 'failure',
        if (status == 0) 'reason': 'network',
      },
    );
  }

  /// An uncaught error, by kind only (messages may hold user content).
  void error(Object failure, {String? library}) => _record(
    'error',
    data: {'error_type': studyErrorType(failure, library: library)},
  );

  /// Called by the diary whenever the visible page or edit mode changes.
  void showPage(int? page, {int? pageCount, bool editing = false}) {
    if (page == _page && editing == _editing && pageCount == _pageCount) {
      return;
    }
    _page = page;
    _pageCount = pageCount;
    _editing = editing;
    if (page == null) return;
    _record(
      'page_view',
      data: {'page': page, 'pages': ?pageCount, 'editing': editing},
    );
  }

  void _keepSemantics(bool keep) {
    _semantics?.dispose();
    _semantics = keep ? SemanticsBinding.instance.ensureSemantics() : null;
  }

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
      'page': ?(screen == 'diary' ? _page : null),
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

  Map<String, dynamic> _exportData(Map<String, dynamic> record) => {
    'schema_version': record['schema_version'],
    'session_id': record['session_id'],
    'started_at': record['started_at'],
    'ended_at': record['ended_at'],
    'server_consent': record['server_consent'] == true,
    'storage_incomplete': record['storage_incomplete'] == true,
    'events': _events('$_prefix${record['session_id']}'),
  };

  void export(Map<String, dynamic> record) {
    final id = record['session_id'];
    final contents = jsonEncode(_exportData(record));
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
        'element': ?studyElementAt(start),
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
  const StudyControl({super.key, this.compact = false});

  final bool compact;

  Future<void> _confirmStart(BuildContext context, StudySession study) async {
    await showStudioDialog<void>(
      context: context,
      screen: 'study_consent',
      builder: (dialog) => AlertDialog(
        title: const Text('사용 측정 시작'),
        content: Text(
          Api.demo
              ? '방문 화면, 다이어리 장, 사용 기능, 누른 버튼, 터치 위치와 시간, 요청·작업 성공 여부와 오류 종류가 이 브라우저에 저장돼요. 언제든 측정을 끝내고 내려받을 수 있어요.'
              : '방문 화면, 다이어리 장, 사용 기능, 누른 버튼, 터치 위치와 시간, 요청·작업 성공 여부와 오류 종류가 기록돼요. 입력한 글은 기록하지 않아요. 측정을 종료하면 평가를 위해 서버에 저장돼요. 저장된 기록은 공개되지 않으며 운영자가 평가 분석에 사용해요. 브라우저에서 기록을 내려받을 수 있어요.',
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
      await showStudioDialog<void>(
        context: context,
        screen: 'study_records',
        builder: (dialog) => ListenableBuilder(
          listenable: study,
          builder: (context, _) {
            final records = study.savedSessions();
            return SimpleDialog(
              title: const Text('측정 기록'),
              children: [
                if (records.isEmpty)
                  const Padding(
                    padding: EdgeInsets.all(24),
                    child: Text('저장된 측정 기록이 없어요.'),
                  ),
                for (final record in records)
                  ListTile(
                    title: Text(
                      '${DateTime.parse(record['started_at']).toLocal().toString().substring(0, 19)}'
                      '${record['ended_at'] == null ? ' · 종료 전' : ''}',
                    ),
                    subtitle: switch (study.serverStatus(record)) {
                      final status? => Text(status),
                      _ => null,
                    },
                    onTap: () => study.export(record),
                    leading: const Icon(Icons.download_outlined),
                    trailing:
                        study.canUpload(record) &&
                            record['server_saved'] != true &&
                            study.serverStatus(record) != '서버 저장 완료'
                        ? IconButton(
                            tooltip: '서버 저장 다시 시도',
                            onPressed: study.serverStatus(record) == '서버에 저장 중'
                                ? null
                                : () => study.saveToServer(record),
                            icon: const Icon(Icons.cloud_upload_outlined),
                          )
                        : null,
                  ),
              ],
            );
          },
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

  void _toggle(BuildContext context, StudySession study) {
    if (!study.active) {
      _confirmStart(context, study);
      return;
    }
    study.stop();
    if (!Api.demo) {
      ScaffoldMessenger.of(context).showSnackBar(
        const SnackBar(content: Text('측정을 종료했어요. 측정 기록에서 서버 저장 상태를 볼 수 있어요.')),
      );
    }
  }

  @override
  Widget build(BuildContext context) {
    final study = StudySession.instance;
    return ListenableBuilder(
      listenable: study,
      builder: (context, _) {
        final label = study.active ? '측정 종료' : '측정 시작';
        return Row(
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
            if (compact)
              IconButton(
                tooltip: label,
                onPressed: () => _toggle(context, study),
                icon: Icon(
                  study.active
                      ? Icons.stop_circle_outlined
                      : Icons.play_circle_outline,
                  color: Theme.of(context).colorScheme.primary,
                ),
              )
            else
              TextButton(
                style: TextButton.styleFrom(
                  minimumSize: const Size(0, 44),
                  padding: const EdgeInsets.symmetric(horizontal: 6),
                ),
                onPressed: () => _toggle(context, study),
                child: Text(label),
              ),
          ],
        );
      },
    );
  }
}

/// `/api/notebook/pages/book:1:page:2?x=1` -> `/api/notebook/pages/:id`.
String studyRoute(String path) {
  final route = path.split('?').first;
  final word = RegExp(r'^[a-z][a-z_-]{0,30}$');
  final looksLikeId = RegExp(r'^(?=.*[0-9])[a-z0-9-]{8,}$');
  return route
      .split('/')
      .map(
        (part) =>
            part.isEmpty || (word.hasMatch(part) && !looksLikeId.hasMatch(part))
            ? part
            : ':id',
      )
      .join('/');
}

String studyErrorType(Object failure, {String? library}) {
  final kind = switch (failure) {
    TypeError() => 'type_error',
    RangeError() => 'range_error',
    ArgumentError() => 'argument_error',
    StateError() => 'state_error',
    FormatException() => 'format_error',
    UnsupportedError() => 'unsupported_error',
    TimeoutException() => 'timeout',
    FlutterError() => 'flutter_error',
    AssertionError() => 'assertion_error',
    _ => 'other',
  };
  final area = (library ?? '').toLowerCase().replaceAll(RegExp('[^a-z]+'), '_');
  final prefix = area.replaceAll(RegExp(r'^_+|_+$'), '');
  return prefix.isEmpty
      ? kind
      : '${prefix}_$kind'.substring(
          0,
          min(48, prefix.length + kind.length + 1),
        );
}

/// The control under [point] (CSS pixels), from the semantics tree: its role
/// and, only when it is one of the app's fixed strings, its label.
Map<String, String>? studyElementAt(Offset point) {
  for (final view in RendererBinding.instance.renderViews) {
    final root = view.owner?.semanticsOwner?.rootSemanticsNode;
    if (root == null) continue;
    final ratio = view.flutterView.devicePixelRatio;
    final hit = _deepestControl(
      root,
      Offset(point.dx * ratio, point.dy * ratio),
    );
    if (hit != null) return _describeElement(hit.getSemanticsData());
  }
  return null;
}

SemanticsNode? _deepestControl(SemanticsNode node, Offset parentPoint) {
  final transform = node.transform;
  final local = transform == null
      ? parentPoint
      : MatrixUtils.transformPoint(Matrix4.inverted(transform), parentPoint);
  if (!node.rect.contains(local) || node.isInvisible) return null;
  SemanticsNode? found;
  node.visitChildren((child) {
    found = _deepestControl(child, local) ?? found;
    return true;
  });
  return found ?? (_isControl(node) ? node : null);
}

bool _isControl(SemanticsNode node) {
  final data = node.getSemanticsData();
  final flags = data.flagsCollection;
  return flags.isButton ||
      flags.isTextField ||
      flags.isLink ||
      flags.isSlider ||
      data.hasAction(SemanticsAction.tap) ||
      data.hasAction(SemanticsAction.longPress);
}

Map<String, String> _describeElement(SemanticsData data) {
  final flags = data.flagsCollection;
  final role = flags.isTextField
      ? 'text_field'
      : flags.isLink
      ? 'link'
      : flags.isSlider
      ? 'slider'
      : flags.isToggled != Tristate.none || flags.isChecked != CheckedState.none
      ? 'toggle'
      : flags.isButton
      ? 'button'
      : flags.isImage
      ? 'image'
      : 'tappable';
  final label = _fixedLabel(data.label.isNotEmpty ? data.label : data.tooltip);
  return {'role': role, 'label': ?label};
}

String? _fixedLabel(String text) {
  final label = text.split('\n').first.trim();
  if (label.isEmpty) return null;
  if (studyLabels.contains(label)) return label;
  for (final prefix in studyLabelPrefixes) {
    if (label.startsWith(prefix)) return '$prefix…';
  }
  return null;
}
