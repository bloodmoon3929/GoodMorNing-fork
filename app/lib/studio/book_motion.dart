import 'dart:js_interop';
import 'dart:js_interop_unsafe';
import 'dart:math' as math;

import 'package:material_ui/material_ui.dart';
import 'package:flutter/services.dart';
import 'package:web/web.dart' as web;

import 'book_board.dart';
import 'notebook_model.dart';
import 'studio_shell.dart';

class BookMotion extends StatefulWidget {
  const BookMotion({
    super.key,
    required this.document,
    required this.open,
    required this.onOpen,
    required this.onTurn,
    required this.canTurn,
  });

  final NotebookDocument document;
  final bool open;
  final Future<bool> Function() onOpen;
  final Future<bool> Function(int) onTurn;
  final bool Function(int) canTurn;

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
    duration: const Duration(milliseconds: 460),
    value: 1,
  );
  JSFunction? _listener;
  bool _hasOrientation = false;
  bool _opening = false, _working = false;
  int _direction = 1;
  double _drag = 0;
  Offset _angle = Offset.zero;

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
      if (changed && !_hasOrientation && !_reduced) _shine.forward(from: 0);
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

  Widget _cover() => Material(
    color: const Color(0xffd1b397),
    borderRadius: BorderRadius.circular(15),
    child: InkWell(
      borderRadius: BorderRadius.circular(15),
      onTap: _open,
      child: Container(
        decoration: BoxDecoration(
          gradient: const LinearGradient(
            colors: [
              Color(0xff80634b),
              Color(0xffa0866e),
              Color(0xffe4cbae),
              Color(0xffd0ab8b),
            ],
            stops: [0, .11, .14, 1],
          ),
          borderRadius: BorderRadius.circular(15),
          boxShadow: const [
            BoxShadow(
              color: Color(0xff9f886c),
              blurRadius: 4,
              offset: Offset(5, 7),
            ),
          ],
        ),
        child: Column(
          mainAxisAlignment: MainAxisAlignment.center,
          children: [
            const Icon(Icons.auto_stories_outlined, size: 38, color: studioInk),
            const SizedBox(height: 12),
            const Text(
              '나의 수집 다이어리',
              textAlign: TextAlign.center,
              style: TextStyle(fontSize: 20, fontWeight: FontWeight.w700),
            ),
            const SizedBox(height: 12),
            const Text('표지 열기'),
          ],
        ),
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
        final shine = _shine.value;
        final strength = _hasOrientation
            ? .46
            : math.sin(shine * math.pi) * .63;
        final decoration = BookBoard(
          document: widget.document,
          light: _hasOrientation ? _angle : Offset(shine * 2 - 1, 0),
          strength: _reduced ? 0 : strength,
        );
        Widget edge(int direction) => Positioned(
          top: 0,
          bottom: 0,
          left: direction < 0 ? 0 : null,
          right: direction > 0 ? 0 : null,
          width: math.min(64, size.maxWidth * .20),
          child: Semantics(
            label: direction > 0 ? '오른쪽 모서리, 다음 장' : '왼쪽 모서리, 이전 장',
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
                  _turn.value = (_drag / size.maxWidth).clamp(0, .91);
                },
                onHorizontalDragEnd: (_) {
                  if (_drag >= size.maxWidth * .5) {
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
                    child: Icon(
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
        return Focus(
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
          child: Stack(
            fit: StackFit.expand,
            children: [
              decoration,
              if (!_opening && widget.canTurn(-1)) edge(-1),
              if (!_opening && widget.canTurn(1)) edge(1),
              if (_turn.value > 0 && _turn.value < 1 || _opening)
                IgnorePointer(
                  child: Align(
                    alignment: _opening || _direction < 0
                        ? Alignment.centerLeft
                        : Alignment.centerRight,
                    child: Transform(
                      alignment: _opening || _direction < 0
                          ? Alignment.centerLeft
                          : Alignment.centerRight,
                      transform: Matrix4.identity()
                        ..setEntry(3, 2, .001)
                        ..rotateY(
                          (_opening || _direction < 0 ? -1 : 1) *
                              _turn.value *
                              math.pi *
                              .52,
                        ),
                      child: SizedBox(
                        width: size.maxWidth * .62,
                        height: size.maxHeight,
                        child: _opening
                            ? _cover()
                            : DecoratedBox(
                                decoration: BoxDecoration(
                                  borderRadius: BorderRadius.circular(12),
                                  gradient: const LinearGradient(
                                    colors: [
                                      Color(0xffd0b598),
                                      Color(0xfffff7e6),
                                      Color(0xfff2ddbd),
                                    ],
                                  ),
                                  boxShadow: const [
                                    BoxShadow(
                                      color: Color(0x555e4636),
                                      blurRadius: 14,
                                    ),
                                  ],
                                ),
                              ),
                      ),
                    ),
                  ),
                ),
            ],
          ),
        );
      },
    ),
  );
}
