import 'dart:js_interop';
import 'dart:js_interop_unsafe';
import 'dart:math' as math;

import 'package:material_ui/material_ui.dart';
import 'package:flutter/services.dart';
import 'package:flutter/gestures.dart';
import 'package:web/web.dart' as web;

import 'book_board.dart';
import 'study_session.dart';
import 'notebook_model.dart';
import 'studio_art.dart';

/// What the turning sheet is doing.
enum _Motion { none, opening, closing, forward, backward }

/// Call from the gesture that opens the cover so Safari can prompt.
Future<bool> requestBookOrientation() => BookOrientation.request();

/// Permission to read the phone's tilt for the sticker gloss, kept for the
/// whole app session. iOS Safari only asks during a tap, so when the diary
/// appears without one (coming back to the tab, after editing) the next tap
/// anywhere asks instead, and the gloss switches to the gyro then.
class BookOrientation {
  BookOrientation._();

  /// True once tilt can be read; diaries listen for the switch.
  static final ready = ValueNotifier<bool>(false);
  static JSFunction? _onTap;

  static bool get _touch =>
      web.window.matchMedia('(any-pointer: coarse)').matches;

  static JSObject? get _event {
    final candidate = globalContext['DeviceOrientationEvent'];
    return candidate == null ? null : candidate as JSObject;
  }

  /// Asks for permission; only prompts when called during a user gesture.
  static Future<bool> request() async {
    if (ready.value) return true;
    final event = _event;
    if (!_touch || event == null) return false;
    if (event['requestPermission'] == null) return ready.value = true;
    try {
      final result = await event
          .callMethod<JSPromise<JSString>>('requestPermission'.toJS)
          .toDart;
      return ready.value = result.toDart == 'granted';
    } catch (_) {
      return false;
    }
  }

  /// Without a gesture: true if tilt is already available; otherwise the
  /// next tap requests it (and [ready] flips when granted).
  static Future<bool> ensure() async {
    if (ready.value) return true;
    final event = _event;
    if (!_touch || event == null) return false;
    if (event['requestPermission'] == null) return ready.value = true;
    if (_onTap == null) {
      late final JSFunction listener;
      listener = ((web.Event _) {
        web.window.removeEventListener('touchend', listener);
        _onTap = null;
        request();
      }).toJS;
      _onTap = listener;
      web.window.addEventListener('touchend', listener);
    }
    return false;
  }
}

/// A diary that reads like a real book. On wide screens it opens as a
/// two-page spread: the previous page on the left, the current page on the
/// right, and pages turn over the spine. On narrow screens one page shows
/// and turns away like a flip pad. Turning back from the first page closes
/// the cover.
class BookMotion extends StatefulWidget {
  const BookMotion({
    super.key,
    required this.document,
    this.previous,
    this.next,
    this.before,
    this.title = '나의 수집 다이어리',
    this.coverDesign,
    required this.open,
    required this.onOpen,
    required this.onTurn,
    required this.canTurn,
    this.onClose,
    this.onRename,
    this.atFirstPage = false,
    this.appendsPage = false,
    this.onItemLongPress,
    this.editor,
    this.overlay,
    this.openingPermission,
    this.decorateCurrentPage,
  });

  /// The current page, shown on the right of a spread.
  final NotebookDocument document;

  /// The page before [document] (left of the spread) and the ones a turn
  /// reveals. Missing pages are drawn as blank paper.
  final NotebookDocument? previous, next, before;
  final String title;

  /// Cover design name for the front, back and linings.
  final String? coverDesign;
  final bool open;
  final Future<bool>? openingPermission;
  final Future<bool> Function() onOpen;
  final Future<bool> Function(int) onTurn;
  final bool Function(int) canTurn;

  /// Closes the cover; reached by turning back from the first page.
  final VoidCallback? onClose, onRename;
  final bool atFirstPage;

  /// This is the last page: turning forward reveals the back cover.
  final bool appendsPage;

  /// Called when a sticker or photo is long-pressed while reading.
  final void Function(Map<String, dynamic> item, bool photo, Offset at)?
  onItemLongPress;

  /// Replaces the current page while editing; pages do not turn then.
  final Widget? editor;

  /// Laid over the current page (edit tab, edit tools).
  final Widget? overlay;

  /// Wraps the stationary current page without changing its dimensions.
  final Widget Function(Widget page)? decorateCurrentPage;

  @override
  State<BookMotion> createState() => _BookMotionState();
}

class _BookMotionState extends State<BookMotion> with TickerProviderStateMixin {
  late final _turn = AnimationController(
    vsync: this,
    duration: const Duration(milliseconds: 620),
  );
  late final _shine = AnimationController(
    vsync: this,
    duration: const Duration(milliseconds: 640),
    value: 1,
  );
  JSFunction? _listener;
  bool _hasOrientation = false;
  bool _working = false;
  _Motion _motion = _Motion.none;
  int _dragDirection = 0;
  double _drag = 0;
  bool _playedArrival = false;
  Offset _angle = Offset.zero;
  Offset? _pointerLight;

  /// Starts the gyro gloss when tilt is (or later becomes) available.
  void _onOrientationReady() {
    if (BookOrientation.ready.value && widget.open) _startOrientation();
  }

  Future<void> _startOrientation() async {
    if (_listener != null) return;
    final opening = widget.openingPermission;
    final allowed = opening != null
        ? await opening || await BookOrientation.ensure()
        : await BookOrientation.ensure();
    if (!allowed) return;
    if (!mounted || _listener != null) return;
    _listener = ((web.DeviceOrientationEvent event) {
      final beta = event.beta, gamma = event.gamma;
      if (beta == null ||
          gamma == null ||
          !beta.isFinite ||
          !gamma.isFinite ||
          !mounted) {
        return;
      }
      setState(() {
        _hasOrientation = true;
        _angle = Offset(
          (gamma / 45).clamp(-1, 1).toDouble(),
          ((beta - 45) / 45).clamp(-1, 1).toDouble(),
        );
      });
    }).toJS;
    web.window.addEventListener('deviceorientation', _listener);
  }

  bool get _reduced => MediaQuery.disableAnimationsOf(context);
  bool get _editing => widget.editor != null;

  bool _can(int direction) {
    if (_editing || !widget.open) return false;
    if (direction < 0 && widget.atFirstPage) return widget.onClose != null;
    return widget.canTurn(direction);
  }

  Future<void> _play(_Motion motion, {double from = 0}) async {
    setState(() => _motion = motion);
    if (_reduced) {
      _turn.value = 1;
      return;
    }
    _turn.value = from;
    await _turn.forward().orCancel;
  }

  void _settle() {
    if (!mounted) return;
    _turn.value = 0;
    setState(() {
      _working = false;
      _motion = _Motion.none;
    });
  }

  Future<void> _open({double from = 0}) async {
    if (_working) return;
    _working = true;
    _startOrientation();
    try {
      await _play(_Motion.opening, from: from);
      if (mounted) {
        StudySession.instance.action('diary_open');
        await widget.onOpen();
      }
    } on TickerCanceled {
      return;
    } finally {
      _settle();
    }
  }

  Future<void> _next(int direction, {double from = 0}) async {
    if (_working || !_can(direction)) {
      _cancel();
      return;
    }
    _working = true;
    try {
      if (direction < 0 && widget.atFirstPage) {
        await _play(_Motion.closing, from: from);
        if (mounted) {
          StudySession.instance.action('diary_close');
          widget.onClose!();
        }
        return;
      }
      await _play(
        direction > 0 ? _Motion.forward : _Motion.backward,
        from: from,
      );
      if (!mounted) return;
      final changed = await widget.onTurn(direction);
      if (changed && mounted && !_reduced) _shine.forward(from: 0);
    } on TickerCanceled {
      return;
    } finally {
      _settle();
    }
  }

  Future<void> _cancel() async {
    if (_working) return;
    try {
      await _turn
          .animateBack(0, duration: const Duration(milliseconds: 180))
          .orCancel;
      if (mounted && !_working) setState(() => _motion = _Motion.none);
    } on TickerCanceled {
      return;
    }
  }

  @override
  void initState() {
    super.initState();
    BookOrientation.ready.addListener(_onOrientationReady);
    // An already open diary (back from another tab, after editing) uses the
    // gyro too, not only one just opened from its cover.
    if (widget.open) _startOrientation();
  }

  @override
  void didChangeDependencies() {
    super.didChangeDependencies();
    if (_playedArrival || widget.openingPermission == null || !widget.open) {
      return;
    }
    _playedArrival = true;
    _startOrientation();
    if (_reduced) return;
    _motion = _Motion.opening;
    _working = true;
    WidgetsBinding.instance.addPostFrameCallback((_) async {
      if (!mounted) return;
      try {
        await _turn.forward().orCancel;
      } on TickerCanceled {
        return;
      } finally {
        _settle();
      }
    });
  }

  @override
  void didUpdateWidget(BookMotion oldWidget) {
    super.didUpdateWidget(oldWidget);
    if (!widget.open && oldWidget.open) _shine.value = 1;
    if (widget.open && !oldWidget.open) _startOrientation();
  }

  @override
  void dispose() {
    BookOrientation.ready.removeListener(_onOrientationReady);
    if (_listener != null) {
      web.window.removeEventListener('deviceorientation', _listener);
    }
    _turn.dispose();
    _shine.dispose();
    super.dispose();
  }

  Widget _coverFront() => DiaryCover(title: widget.title, design: widget.coverDesign);

  Widget _closedCover() =>
      DiaryCover(
        title: widget.title,
        design: widget.coverDesign,
        onTitleTap: widget.onRename,
      );

  bool get _openingEdge => !widget.open || _motion == _Motion.opening;
  bool get _leftEdge =>
      _motion == _Motion.backward ||
      _motion == _Motion.closing ||
      (_motion == _Motion.none && _can(-1));
  bool get _rightEdge =>
      _openingEdge ||
      _motion == _Motion.forward ||
      (_motion == _Motion.none && _can(1));

  Widget _edgePosition({
    required bool left,
    required double pageW,
    bool single = false,
  }) => Positioned(
    key: ValueKey(left),
    left: left ? 0 : null,
    right: left ? null : 0,
    top: 0,
    bottom: 0,
    width: _openingEdge ? math.min(46, pageW * .22) : math.min(70, pageW * .24),
    child: _edge(left ? -1 : 1, pageW, opening: _openingEdge, single: single),
  );

  @override
  Widget build(BuildContext context) => AnimatedBuilder(
    animation: Listenable.merge([_turn, _shine]),
    builder: (context, _) => LayoutBuilder(
      builder: (context, size) {
        final spread = size.maxWidth >= 560;
        final ratio = spread ? .64 : .6;
        final pageW = math.min(
          spread ? size.maxWidth / 2 : size.maxWidth,
          size.maxHeight * ratio,
        );
        final pageH = pageW / ratio;
        return Center(
          child: Semantics(
            label: '다이어리 본문',
            container: true,
            explicitChildNodes: true,
            child: SizedBox(
              width: spread ? pageW * 2 : pageW,
              height: pageH,
              child: _book(spread, pageW, pageH),
            ),
          ),
        );
      },
    ),
  );

  Widget _book(bool spread, double pageW, double pageH) {
    final t = _turn.value;
    final motion = _motion;
    final closed = !widget.open && motion != _Motion.opening;
    final sweeping = !_reduced && _shine.isAnimating;
    final turning =
        !_reduced &&
        (motion == _Motion.forward || motion == _Motion.backward) &&
        t > 0 &&
        t < 1;
    final light = _editing
        ? const Offset(-.25, -.35)
        : turning
        ? Offset((t * 2 - 1) * (motion == _Motion.forward ? 1 : -1), -.24)
        : sweeping
        ? Offset(_shine.value * 2 - 1, -.18)
        : _hasOrientation
        ? _angle
        : _pointerLight ?? const Offset(-.25, -.35);
    final strength = turning
        ? .25 + .75 * math.pow(math.sin(t * math.pi), 2)
        : sweeping
        ? .16 + .84 * math.pow(math.sin(_shine.value * math.pi), 2)
        : _hasOrientation || _pointerLight != null
        ? .74
        : .18;
    Widget right(NotebookDocument? doc) => doc == null
        ? _blank(widget.document)
        : BookBoard(
            document: doc,
            light: light,
            strength: strength,
            onItemLongPress: widget.onItemLongPress,
          );
    Widget left(NotebookDocument? doc, {bool firstPage = false}) => firstPage
        ? DiaryCoverLining(title: widget.title, design: widget.coverDesign)
        : doc == null
        ? _blank(widget.document, left: true)
        : BookBoard(
            document: doc,
            left: true,
            light: light,
            strength: strength,
            showHint: false,
            onItemLongPress: widget.onItemLongPress,
          );

    final current = widget.editor ?? right(widget.document);
    final previousFirst = widget.atFirstPage;

    if (!spread) return _single(pageW, pageH, current, right, closed);

    // Positions inside the spread: left page at 0, right page at pageW.
    // A closed book shows only its front cover, centred.
    final coverShift = switch (motion) {
      _Motion.opening => -pageW / 2 * (1 - t),
      _Motion.closing => -pageW / 2 * t,
      _ => closed ? -pageW / 2 : 0.0,
    };
    Widget? leftBase, sheet;
    Widget rightBase;
    switch (motion) {
      case _Motion.opening:
        rightBase = current;
        sheet = _leaf(
          pageW,
          hingeLeft: true,
          t: t,
          front: _coverFront(),
          back: DiaryCoverLining(title: widget.title, design: widget.coverDesign),
        );
      case _Motion.closing:
        rightBase = current;
        sheet = _leaf(
          pageW,
          hingeLeft: false,
          t: t,
          front: DiaryCoverLining(title: widget.title, design: widget.coverDesign),
          back: _coverFront(),
        );
      case _Motion.forward:
        leftBase = left(widget.previous, firstPage: previousFirst);
        rightBase = widget.appendsPage
            ? DiaryCoverLining(title: widget.title, design: widget.coverDesign)
            : right(widget.next);
        sheet = _leaf(
          pageW,
          hingeLeft: true,
          t: t,
          front: current,
          back: left(widget.document),
        );
      case _Motion.backward:
        leftBase = left(widget.before, firstPage: _previousIsFirst);
        rightBase = current;
        sheet = _leaf(
          pageW,
          hingeLeft: false,
          t: t,
          front: left(widget.previous),
          back: right(widget.previous),
        );
      case _Motion.none:
        if (closed) {
          rightBase = _closedCover();
        } else {
          leftBase = left(widget.previous, firstPage: previousFirst);
          rightBase = current;
        }
    }
    return Transform.translate(
      offset: Offset(coverShift, 0),
      child: Stack(
        clipBehavior: Clip.none,
        children: [
          if (leftBase != null)
            Positioned(
              left: 0,
              top: 0,
              width: pageW,
              height: pageH,
              child: leftBase,
            ),
          Positioned(
            left: pageW,
            top: 0,
            width: pageW,
            height: pageH,
            child: motion != _Motion.none
                ? IgnorePointer(child: rightBase)
                : closed
                ? rightBase
                : _reading(rightBase, pageW, pageH),
          ),
          if (sheet != null)
            Positioned(
              left: motion == _Motion.backward || motion == _Motion.closing
                  ? 0
                  : pageW,
              top: 0,
              width: pageW,
              height: pageH,
              child: IgnorePointer(child: sheet),
            ),
          if (_leftEdge) _edgePosition(left: true, pageW: pageW),
          if (_rightEdge) _edgePosition(left: false, pageW: pageW),
          if (widget.overlay != null && !closed && motion == _Motion.none)
            Positioned(
              left: pageW,
              top: 0,
              width: pageW,
              height: pageH,
              child: widget.overlay!,
            ),
        ],
      ),
    );
  }

  /// Whether the page before the current one is the diary's first page, so
  /// that turning back shows the cover lining beneath it.
  bool get _previousIsFirst => widget.previous?.key == firstNotebookPage;

  Widget _single(
    double pageW,
    double pageH,
    Widget current,
    Widget Function(NotebookDocument?) right,
    bool closed,
  ) {
    final t = _turn.value;
    Widget? base, sheet;
    switch (_motion) {
      case _Motion.opening:
        base = current;
        sheet = _leaf(
          pageW,
          hingeLeft: true,
          t: t,
          front: _coverFront(),
          back: DiaryCoverLining(title: widget.title, design: widget.coverDesign),
        );
      case _Motion.closing:
        base = current;
        sheet = _flap(_coverFront(), 1 - t);
      case _Motion.forward:
        base = widget.appendsPage
            ? DiaryCoverLining(title: widget.title, design: widget.coverDesign)
            : right(widget.next);
        sheet = _flap(current, t);
      case _Motion.backward:
        base = current;
        sheet = _flap(right(widget.previous), 1 - t);
      case _Motion.none:
        base = closed ? _closedCover() : current;
    }
    return RawGestureDetector(
      behavior: HitTestBehavior.opaque,
      excludeFromSemantics: true,
      gestures: {
        if (!closed && !_editing)
          _PageSwipeRecognizer:
              GestureRecognizerFactoryWithHandlers<_PageSwipeRecognizer>(
                _PageSwipeRecognizer.new,
                (recognizer) => recognizer
                  ..dragStartBehavior = DragStartBehavior.down
                  ..onlyAcceptDragOnThreshold = true
                  ..onStart = (_) {
                    _drag = 0;
                  }
                  ..onUpdate = (event) {
                    if (_working || event.delta.dx == 0) return;
                    if (_motion == _Motion.none) {
                      final direction = event.delta.dx < 0 ? 1 : -1;
                      if (!_can(direction)) return;
                      _beginDrag(direction);
                    }
                    _moveDrag(event.delta.dx, pageW, single: true);
                  }
                  ..onEnd = (event) {
                    if (_motion != _Motion.none) {
                      _finishDrag(event.primaryVelocity ?? 0, single: true);
                    }
                  }
                  ..onCancel = _cancel,
              ),
      },
      child: Stack(
        fit: StackFit.expand,
        children: [
          _motion != _Motion.none
              ? IgnorePointer(child: base)
              : closed
              ? base
              : _reading(base, pageW, pageH),
          if (sheet != null) IgnorePointer(child: sheet),
          if (_leftEdge) _edgePosition(left: true, pageW: pageW, single: true),
          if (_rightEdge)
            _edgePosition(left: false, pageW: pageW, single: true),
          if (widget.overlay != null && !closed && _motion == _Motion.none)
            widget.overlay!,
        ],
      ),
    );
  }

  /// A leaf turning over the spine through 180°: [front] shows until it
  /// stands upright, then its [back] (mirrored back to readable).
  Widget _leaf(
    double pageW, {
    required bool hingeLeft,
    required double t,
    required Widget front,
    required Widget back,
  }) {
    final angle = t * math.pi;
    final showBack = angle > math.pi / 2;
    final lift = math.sin(angle);
    return Transform(
      alignment: hingeLeft ? Alignment.centerLeft : Alignment.centerRight,
      transform: Matrix4.identity()
        ..setEntry(3, 2, .0011)
        ..rotateY(hingeLeft ? angle : -angle),
      child: DecoratedBox(
        decoration: BoxDecoration(
          boxShadow: [
            BoxShadow(
              color: Colors.black.withValues(alpha: .28 * lift),
              blurRadius: 22,
              offset: Offset(hingeLeft ? -8 : 8, 6),
            ),
          ],
        ),
        child: Stack(
          fit: StackFit.expand,
          children: [
            if (showBack) Transform.flip(flipX: true, child: back) else front,
            // The page darkens as it turns away from the light, and a soft
            // fold highlight runs along the curling edge.
            DecoratedBox(
              decoration: BoxDecoration(
                gradient: LinearGradient(
                  begin: hingeLeft == !showBack
                      ? Alignment.centerLeft
                      : Alignment.centerRight,
                  end: hingeLeft == !showBack
                      ? Alignment.centerRight
                      : Alignment.centerLeft,
                  colors: [
                    Colors.black.withValues(alpha: .05 * lift),
                    Colors.black.withValues(alpha: .26 * lift),
                    Colors.white.withValues(alpha: .1 * lift),
                  ],
                  stops: const [0, .82, 1],
                ),
              ),
            ),
          ],
        ),
      ),
    );
  }

  /// A single page hinged on its left edge, turned [t] of the way to edge-on.
  Widget _flap(Widget face, double t) {
    final angle = t * math.pi / 2;
    return Transform(
      alignment: Alignment.centerLeft,
      transform: Matrix4.identity()
        ..setEntry(3, 2, .0011)
        ..rotateY(angle),
      child: Stack(
        fit: StackFit.expand,
        children: [
          face,
          ColoredBox(
            color: Colors.black.withValues(alpha: .32 * math.sin(angle)),
          ),
        ],
      ),
    );
  }

  Widget _blank(NotebookDocument style, {bool left = false}) => BookBoard(
    document: NotebookDocument(style.key, {
      'paperStyle': style.data['paperStyle'],
    }),
    left: left,
    showHint: false,
  );

  /// The current page while reading: hover light, keyboard turning and a
  /// draggable fore-edge corner.
  Widget _reading(Widget page, double pageW, double pageH) => MouseRegion(
    onHover: (event) {
      if (_reduced || _hasOrientation) return;
      final point = event.localPosition;
      setState(
        () => _pointerLight = Offset(
          (point.dx / pageW * 2 - 1).clamp(-1, 1).toDouble(),
          (point.dy / pageH * 2 - 1).clamp(-1, 1).toDouble(),
        ),
      );
    },
    onExit: (_) {
      if (mounted && _pointerLight != null) {
        setState(() => _pointerLight = null);
      }
    },
    child: Focus(
      onKeyEvent: (_, event) {
        if (event is! KeyDownEvent || _editing) return KeyEventResult.ignored;
        if (event.logicalKey == LogicalKeyboardKey.arrowRight && _can(1)) {
          _next(1);
          return KeyEventResult.handled;
        }
        if (event.logicalKey == LogicalKeyboardKey.arrowLeft && _can(-1)) {
          _next(-1);
          return KeyEventResult.handled;
        }
        return KeyEventResult.ignored;
      },
      child: widget.decorateCurrentPage?.call(page) ?? page,
    ),
  );

  void _beginDrag(int direction, {bool opening = false}) {
    if (_working) return;
    _dragDirection = direction;
    _drag = 0;
    setState(
      () => _motion = opening
          ? _Motion.opening
          : direction > 0
          ? _Motion.forward
          : widget.atFirstPage
          ? _Motion.closing
          : _Motion.backward,
    );
  }

  void _moveDrag(double dx, double pageW, {required bool single}) {
    if (_working) return;
    _drag -= dx * _dragDirection;
    final distance = single ? (pageW * .75).clamp(130.0, 240.0) : pageW * 1.6;
    _turn.value = (_drag / distance).clamp(0, .92);
  }

  void _finishDrag(
    double velocity, {
    required bool single,
    bool opening = false,
  }) {
    if (_working) return;
    final forwardFling =
        _drag > 12 && -velocity * _dragDirection > (single ? 360 : 650);
    if (_turn.value < .22 && !forwardFling) {
      _cancel();
      return;
    }
    if (opening) {
      _open(from: _turn.value);
    } else {
      _next(_dragDirection, from: _turn.value);
    }
  }

  Widget _edge(
    int direction,
    double pageW, {
    required bool opening,
    required bool single,
  }) => Semantics(
    excludeSemantics: true,
    label: opening
        ? '오른쪽 모서리, 다이어리 펼치기'
        : direction < 0
        ? widget.atFirstPage
              ? '왼쪽 모서리, 표지 닫기'
              : '왼쪽 모서리, 이전 장'
        : widget.appendsPage
        ? '오른쪽 모서리, 책 뒷면'
        : '오른쪽 모서리, 다음 장',
    hint: '모서리를 끌어 넘기기',
    button: true,
    onTap: opening ? _open : () => _next(direction),
    child: MouseRegion(
      cursor: SystemMouseCursors.grab,
      child: Focus(
        onKeyEvent: (_, event) {
          if (!opening ||
              event is! KeyDownEvent ||
              (event.logicalKey != LogicalKeyboardKey.enter &&
                  event.logicalKey != LogicalKeyboardKey.space)) {
            return KeyEventResult.ignored;
          }
          _open();
          return KeyEventResult.handled;
        },
        child: GestureDetector(
          behavior: HitTestBehavior.opaque,
          dragStartBehavior: DragStartBehavior.down,
          onHorizontalDragStart: single && !opening
              ? null
              : (_) => _beginDrag(direction, opening: opening),
          onHorizontalDragUpdate: single && !opening
              ? null
              : (event) => _moveDrag(event.delta.dx, pageW, single: single),
          onHorizontalDragEnd: single && !opening
              ? null
              : (event) => _finishDrag(
                  event.primaryVelocity ?? 0,
                  single: single,
                  opening: opening,
                ),
          onHorizontalDragCancel: single && !opening ? null : _cancel,
          child: Align(
            alignment: direction > 0
                ? Alignment.bottomRight
                : Alignment.bottomLeft,
            child: Padding(
              padding: const EdgeInsets.all(14),
              child: !opening && direction > 0 && widget.appendsPage
                  ? const Tooltip(
                      message: '마지막 장이에요. 넘기면 책 뒷면이 나와요',
                      child: Icon(
                        Icons.turn_left,
                        size: 16,
                        color: Color(0xff8b7358),
                      ),
                    )
                  : Icon(
                      direction > 0 ? Icons.turn_left : Icons.turn_right,
                      size: 16,
                      color: const Color(0xff8b7358),
                    ),
            ),
          ),
        ),
      ),
    ),
  );
}

/// Let the outer vertical scroll win near-diagonal touches on a single page.
class _PageSwipeRecognizer extends HorizontalDragGestureRecognizer {
  Offset _travel = Offset.zero;

  @override
  bool isPointerAllowed(PointerEvent event) =>
      !_trackingPointer && super.isPointerAllowed(event);

  bool _trackingPointer = false;

  @override
  void addAllowedPointer(PointerDownEvent event) {
    _trackingPointer = true;
    _travel = Offset.zero;
    super.addAllowedPointer(event);
  }

  @override
  void handleEvent(PointerEvent event) {
    if (event is PointerMoveEvent) _travel += event.delta;
    if (event is PointerPanZoomUpdateEvent) _travel = event.pan;
    super.handleEvent(event);
  }

  @override
  bool hasSufficientGlobalDistanceToAccept(
    PointerDeviceKind pointerDeviceKind,
    double? deviceTouchSlop,
  ) =>
      _travel.dx.abs() > _travel.dy.abs() * 1.25 &&
      super.hasSufficientGlobalDistanceToAccept(
        pointerDeviceKind,
        deviceTouchSlop,
      );

  @override
  void didStopTrackingLastPointer(int pointer) {
    _trackingPointer = false;
    super.didStopTrackingLastPointer(pointer);
  }
}
