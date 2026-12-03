import 'dart:js_interop';
import 'dart:js_interop_unsafe';
import 'dart:math' as math;

import 'package:material_ui/material_ui.dart';
import 'package:flutter/services.dart';
import 'package:web/web.dart' as web;

import 'book_board.dart';
import 'notebook_model.dart';
import 'studio_art.dart';

class BookMotion extends StatefulWidget {
  const BookMotion({
    super.key,
    required this.document,
    this.title = '나의 수집 다이어리',
    required this.open,
    required this.onOpen,
    required this.onTurn,
    required this.canTurn,
    this.appendsPage = false,
    this.onItemTap,
  });

  final NotebookDocument document;
  final String title;
  final bool open;
  final Future<bool> Function() onOpen;
  final Future<bool> Function(int) onTurn;
  final bool Function(int) canTurn;

  /// Turning forward from this page adds a new page instead of opening one.
  final bool appendsPage;

  /// Called when a sticker or photo is tapped while reading.
  final void Function(Map<String, dynamic> item, bool photo)? onItemTap;

  @override
  State<BookMotion> createState() => _BookMotionState();
}

class _BookMotionState extends State<BookMotion> with TickerProviderStateMixin {
  late final _turn = AnimationController(
    vsync: this,
    duration: const Duration(milliseconds: 240),
  );
  late final _shine = AnimationController(
    vsync: this,
    duration: const Duration(milliseconds: 640),
    value: 1,
  );
  JSFunction? _listener;
  bool _hasOrientation = false;
  bool _opening = false, _working = false;
  int _direction = 1;
  double _drag = 0;
  Offset _angle = Offset.zero;
  Offset? _pointerLight;

  Future<void> _startOrientation() async {
    if (_listener != null ||
        !web.window.matchMedia('(any-pointer: coarse)').matches) {
      return;
    }
    final candidate = globalContext['DeviceOrientationEvent'];
    if (candidate == null) return;
    final ctor = candidate as JSObject;
    final request = ctor['requestPermission'];
    if (request != null) {
      try {
        final result = await ctor
            .callMethod<JSPromise<JSString>>('requestPermission'.toJS)
            .toDart;
        if (result.toDart != 'granted') return;
      } catch (_) {
        return;
      }
    }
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

  Future<void> _open() async {
    if (_working) return;
    setState(() {
      _working = true;
      _opening = true;
    });
    _startOrientation();
    try {
      if (!_reduced) await _turn.forward().orCancel;
      if (mounted) await widget.onOpen();
    } on TickerCanceled {
      return;
    } finally {
      if (mounted) {
        _turn.value = 0;
        setState(() {
          _working = false;
          _opening = false;
        });
      }
    }
  }

  Future<void> _next(int direction) async {
    if (_working || !widget.canTurn(direction)) {
      _cancel();
      return;
    }
    _direction = direction;
    _working = true;
    try {
      if (!_reduced) await _turn.forward().orCancel;
      if (!mounted) return;
      final changed = await widget.onTurn(direction);
      if (!mounted) return;
      _turn.value = 0;
      if (changed && !_reduced) _shine.forward(from: 0);
    } on TickerCanceled {
      return;
    } finally {
      _working = false;
    }
  }

  void _cancel() {
    if (!_working) {
      _turn.animateBack(0, duration: const Duration(milliseconds: 160));
    }
  }

  @override
  void didUpdateWidget(BookMotion oldWidget) {
    super.didUpdateWidget(oldWidget);
    if (!widget.open && oldWidget.open) _shine.value = 1;
  }

  @override
  void dispose() {
    if (_listener != null) {
      web.window.removeEventListener('deviceorientation', _listener);
    }
    _turn.dispose();
    _shine.dispose();
    super.dispose();
  }

  Widget _cover() => Semantics(
    button: true,
    label: '다이어리 표지 열기',
    child: GestureDetector(
      onTap: _open,
      child: MouseRegion(
        cursor: SystemMouseCursors.click,
        child: DiaryCover(title: widget.title, hint: '눌러서 펼치기'),
      ),
    ),
  );

  @override
  Widget build(BuildContext context) => AnimatedBuilder(
    animation: Listenable.merge([_turn, _shine]),
    builder: (context, _) => LayoutBuilder(
      builder: (context, size) {
        if (!widget.open && !_opening) {
          return Center(
            child: SizedBox(
              height: math.min(size.maxHeight - 12, 560),
              width: math.min(
                size.maxWidth * .82,
                math.min(size.maxHeight * .71, 390),
              ),
              child: _cover(),
            ),
          );
        }
        final spread = size.maxWidth >= 450;
        final pageWidth = spread ? size.maxWidth / 2 : size.maxWidth;
        final sweeping = !_reduced && _shine.isAnimating;
        final tilt = _turn.value;
        final turningLight = !_reduced && !_opening && tilt > 0 && tilt < 1;
        final light = turningLight
            ? Offset((tilt * 2 - 1) * _direction, -.35)
            : sweeping
            ? Offset(_shine.value * 2 - 1, -.18)
            : _hasOrientation
            ? _angle
            : _pointerLight ?? const Offset(-.25, -.35);
        final strength = turningLight
            ? .25 + .66 * math.sin(tilt * math.pi)
            : sweeping
            ? .22 + .68 * math.sin(_shine.value * math.pi)
            : _hasOrientation || _pointerLight != null
            ? .52
            : .25;
        final decoration = BookBoard(
          document: widget.document,
          light: light,
          strength: strength,
          onItemTap: widget.onItemTap,
        );
        final turning = _turn.value > 0 && _turn.value < 1 && !_opening;
        final forward = _direction > 0;
        // Plain paper stands in for the page that is not loaded yet.
        final blank = BookBoard(
          document: NotebookDocument(widget.document.key, {
            'paperStyle': widget.document.data['paperStyle'],
          }),
          showHint: false,
        );
        Widget edge(int direction) => Positioned(
          top: 0,
          bottom: 0,
          left: direction < 0 ? 0 : null,
          right: direction > 0 ? 0 : null,
          width: math.min(64, pageWidth * .24),
          child: Semantics(
            label: direction < 0
                ? '왼쪽 모서리, 이전 장'
                : widget.appendsPage
                ? '오른쪽 모서리, 새 장 추가'
                : '오른쪽 모서리, 다음 장',
            hint: '모서리를 끌어 넘기기. 키보드는 좌우 방향키를 사용하세요.',
            onIncrease: direction > 0 && widget.canTurn(1)
                ? () => _next(1)
                : null,
            onDecrease: direction < 0 && widget.canTurn(-1)
                ? () => _next(-1)
                : null,
            child: MouseRegion(
              cursor: widget.canTurn(direction)
                  ? SystemMouseCursors.grab
                  : MouseCursor.defer,
              child: GestureDetector(
                behavior: HitTestBehavior.opaque,
                onHorizontalDragStart: (_) {
                  if (_working) return;
                  _direction = direction;
                  _drag = 0;
                },
                onHorizontalDragUpdate: (event) {
                  if (_working ||
                      _direction != direction ||
                      !widget.canTurn(direction)) {
                    return;
                  }
                  _drag -= event.delta.dx * direction;
                  _turn.value = (_drag / pageWidth).clamp(0, .91);
                },
                onHorizontalDragEnd: (_) {
                  if (_drag >= pageWidth * .5) {
                    _next(direction);
                  } else {
                    _cancel();
                  }
                },
                onHorizontalDragCancel: _cancel,
                child: Align(
                  alignment: direction > 0
                      ? Alignment.bottomRight
                      : Alignment.bottomLeft,
                  child: Padding(
                    padding: const EdgeInsets.all(13),
                    child: direction > 0 && widget.appendsPage
                        ? const Tooltip(
                            message: '넘기면 새 장이 추가돼요',
                            child: Icon(
                              Icons.note_add_outlined,
                              size: 20,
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
        final readingPage = Focus(
          onKeyEvent: (_, event) {
            if (event is! KeyDownEvent) return KeyEventResult.ignored;
            if (event.logicalKey == LogicalKeyboardKey.arrowRight &&
                widget.canTurn(1)) {
              _next(1);
              return KeyEventResult.handled;
            }
            if (event.logicalKey == LogicalKeyboardKey.arrowLeft &&
                widget.canTurn(-1)) {
              _next(-1);
              return KeyEventResult.handled;
            }
            return KeyEventResult.ignored;
          },
          child: ClipRect(
            child: Stack(
              fit: StackFit.expand,
              children: [
                // Turning forward lifts this page off the next one.
                turning && forward ? blank : decoration,
                if (!_opening && widget.canTurn(-1)) edge(-1),
                if (!_opening && widget.canTurn(1)) edge(1),
                if (turning || _opening)
                  IgnorePointer(
                    child: _sheet(
                      _opening ? _cover() : (forward ? decoration : blank),
                      forward: _opening || forward,
                    ),
                  ),
              ],
            ),
          ),
        );
        final responsivePage = MouseRegion(
          onHover: (event) {
            if (_reduced || _hasOrientation) return;
            final point = event.localPosition;
            setState(
              () => _pointerLight = Offset(
                (point.dx / pageWidth * 2 - 1).clamp(-1, 1).toDouble(),
                (point.dy / size.maxHeight * 2 - 1).clamp(-1, 1).toDouble(),
              ),
            );
          },
          onExit: (_) {
            if (mounted && _pointerLight != null) {
              setState(() => _pointerLight = null);
            }
          },
          child: readingPage,
        );
        if (!spread) return responsivePage;
        return Row(
          crossAxisAlignment: CrossAxisAlignment.stretch,
          children: [
            Expanded(
              child: Opacity(
                opacity: _opening ? _turn.value : 1,
                child: Transform.flip(
                  flipX: true,
                  child: const DiaryPageFrame(
                    paper: diaryPaper,
                    rings: false,
                    child: SizedBox.expand(),
                  ),
                ),
              ),
            ),
            Expanded(child: responsivePage),
          ],
        );
      },
    ),
  );

  /// The page being turned: hinged on the left spine, its free edge folds
  /// back toward the spine and the page darkens as it turns from the light.
  Widget _sheet(Widget face, {required bool forward}) {
    final t = _turn.value;
    final angle = (forward ? t : 1 - t) * math.pi / 2;
    return Transform(
      alignment: Alignment.centerLeft,
      transform: Matrix4.identity()
        ..setEntry(3, 2, .0009)
        ..rotateY(_opening ? angle : -angle),
      child: DecoratedBox(
        decoration: BoxDecoration(
          borderRadius: BorderRadius.circular(14),
          boxShadow: [
            BoxShadow(
              color: Colors.black.withValues(alpha: .25 * math.sin(angle * 2)),
              blurRadius: 18,
              offset: const Offset(6, 0),
            ),
          ],
        ),
        child: Stack(
          fit: StackFit.expand,
          children: [
            face,
            ColoredBox(
              color: Colors.black.withValues(alpha: .32 * math.sin(angle)),
            ),
          ],
        ),
      ),
    );
  }
}
