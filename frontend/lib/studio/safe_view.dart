import 'dart:math' as math;

import 'package:material_ui/material_ui.dart';

import 'book_board.dart';
import 'notebook_model.dart';
import 'notebook_view_model.dart';
import 'studio_art.dart';

/// Geometry of the pre-rendered safe (scripts/render_safe.py). Blender units:
/// the door spans x 0..1 and z 0..1.15 with its hinge on x = 0, and the
/// orthographic camera frames x -0.36..1.10 by z -0.16..1.26.
abstract final class _Safe {
  static const left = -.36, right = 1.10, bottom = -.16, top = 1.26;
  static const width = right - left, height = top - bottom;
  static const frames = 24, dialFrames = 8, openDegrees = 105.0;
  static const doorWidth = 1.0, doorHeight = 1.15;
  static const panel = (x0: .08, z0: .08, x1: .70, z1: 1.07);
  static const dial = (x: .84, z: .66, r: .1);

  /// The two shelves inside, as floor and ceiling heights.
  static const shelves = [
    (floor: .60, ceiling: 1.15),
    (floor: .03, ceiling: .575),
  ];

  /// Opening progress (0..1) to a frame: the dial turns for the first 30%,
  /// then the door swings.
  static int frame(double value) => value <= .3
      ? (value / .3 * (dialFrames - 1)).round()
      : dialFrames - 1 + ((value - .3) / .7 * (frames - dialFrames)).round();

  static double angle(int frame) => frame < dialFrames
      ? 0
      : openDegrees * (frame - dialFrames + 1) / (frames - dialFrames);

  static String paint(int frame) =>
      'assets/safe/door_paint_${frame.toString().padLeft(2, '0')}.webp';
  static String metal(int frame) =>
      'assets/safe/door_metal_${frame.toString().padLeft(2, '0')}.webp';
}

/// The safe on the home screen: a 3D-rendered body and door (frames from
/// Blender, the door tinted with [color]), the diaries standing on two
/// shelves inside, and the decorations on the door face.
class SafeView extends StatefulWidget {
  const SafeView({
    super.key,
    required this.open,
    required this.color,
    required this.books,
    required this.onOpenBook,
    this.onUnlock,
    this.onLock,
    this.onNewBook,
    this.door,
    this.compact = false,
  });
  final bool open, compact;
  final Color color;
  final List<Map<String, dynamic>> books;
  final ValueChanged<String> onOpenBook;
  final VoidCallback? onUnlock, onLock, onNewBook;

  /// Stickers and polaroids on the door face.
  final Widget? door;

  @override
  State<SafeView> createState() => _SafeViewState();
}

class _SafeViewState extends State<SafeView> {
  bool _precached = false;
  int _shelfPage = 0;

  @override
  void didChangeDependencies() {
    super.didChangeDependencies();
    if (_precached) return;
    _precached = true;
    precacheImage(const AssetImage('assets/safe/safe_body.webp'), context);
    for (var i = 0; i < _Safe.frames; i++) {
      precacheImage(AssetImage(_Safe.paint(i)), context);
      precacheImage(AssetImage(_Safe.metal(i)), context);
    }
  }

  @override
  Widget build(BuildContext context) => LayoutBuilder(
    builder: (context, size) {
      final fit = math.min(
        size.maxWidth / _Safe.width,
        size.maxHeight / _Safe.height,
      );
      final s = fit * (widget.compact ? .82 : 1);
      Rect unit(double x0, double z0, double x1, double z1) => Rect.fromLTRB(
        (x0 - _Safe.left) * s,
        (_Safe.top - z1) * s,
        (x1 - _Safe.left) * s,
        (_Safe.top - z0) * s,
      );
      return Center(
        child: SizedBox(
          width: _Safe.width * s,
          height: _Safe.height * s,
          child: TweenAnimationBuilder<double>(
            tween: Tween(end: widget.open ? 1 : 0),
            duration: MediaQuery.disableAnimationsOf(context)
                ? Duration.zero
                : const Duration(milliseconds: 1100),
            curve: Curves.easeInOutCubic,
            builder: (context, value, _) {
              final frame = _Safe.frame(value);
              final degrees = _Safe.angle(frame);
              final theta = degrees * math.pi / 180;
              final opening = Rect.fromLTWH(
                0,
                0,
                _Safe.doorWidth,
                _Safe.doorHeight,
              );
              final cavity = unit(
                opening.left,
                opening.top,
                opening.right,
                opening.bottom,
              );
              final panel = unit(
                _Safe.panel.x0,
                _Safe.panel.z0,
                _Safe.panel.x1,
                _Safe.panel.z1,
              );
              final hingeX = (0 - _Safe.left) * s;
              final faceAlpha = (1 - (degrees - 62) / 22).clamp(0.0, 1.0);
              final fullyOpen = value > .98;
              return Stack(
                clipBehavior: Clip.none,
                children: [
                  Positioned.fill(
                    child: Image.asset(
                      'assets/safe/safe_body.webp',
                      fit: BoxFit.fill,
                      gaplessPlayback: true,
                      excludeFromSemantics: true,
                    ),
                  ),
                  if (degrees > 0)
                    Positioned.fromRect(
                      rect: cavity,
                      child: _Shelves(
                        books: widget.books,
                        scale: s,
                        page: _shelfPage,
                        onPage: (page) => setState(() => _shelfPage = page),
                        onOpenBook: fullyOpen ? widget.onOpenBook : null,
                        onNewBook: fullyOpen ? widget.onNewBook : null,
                      ),
                    ),
                  Positioned.fill(
                    child: IgnorePointer(
                      child: Stack(
                        fit: StackFit.expand,
                        children: [
                          ColorFiltered(
                            colorFilter: ColorFilter.mode(
                              widget.color,
                              BlendMode.modulate,
                            ),
                            child: Image.asset(
                              _Safe.paint(frame),
                              fit: BoxFit.fill,
                              gaplessPlayback: true,
                              excludeFromSemantics: true,
                            ),
                          ),
                          Image.asset(
                            _Safe.metal(frame),
                            fit: BoxFit.fill,
                            gaplessPlayback: true,
                            excludeFromSemantics: true,
                          ),
                        ],
                      ),
                    ),
                  ),
                  // Decorations ride on the door face: an orthographic swing
                  // about the hinge, matching the render.
                  if (widget.door != null && faceAlpha > 0)
                    Positioned.fromRect(
                      rect: panel,
                      child: Opacity(
                        opacity: faceAlpha,
                        child: Transform(
                          origin: Offset(hingeX - panel.left, 0),
                          transform: Matrix4.diagonal3Values(
                            math.cos(theta),
                            1,
                            1,
                          ),
                          child: IgnorePointer(
                            ignoring: value > 0,
                            child: widget.door,
                          ),
                        ),
                      ),
                    ),
                  if (!widget.open && widget.onUnlock != null && value == 0)
                    ..._closedTargets(unit, panel),
                  if (widget.open && fullyOpen && widget.onLock != null)
                    Positioned.fromRect(
                      rect: unit(-.34, 0, .12, _Safe.doorHeight),
                      child: Semantics(
                        button: true,
                        label: '금고 문 닫기',
                        child: GestureDetector(
                          behavior: HitTestBehavior.opaque,
                          onTap: widget.onLock,
                          child: const MouseRegion(
                            cursor: SystemMouseCursors.click,
                          ),
                        ),
                      ),
                    ),
                ],
              );
            },
          ),
        ),
      );
    },
  );

  /// While shut: the dial (and the rest of the door around the stickers)
  /// unlocks the safe.
  List<Widget> _closedTargets(
    Rect Function(double, double, double, double) unit,
    Rect panel,
  ) {
    final dial = unit(
      _Safe.dial.x - _Safe.dial.r,
      _Safe.dial.z - _Safe.dial.r * 3.2,
      _Safe.dial.x + _Safe.dial.r,
      _Safe.dial.z + _Safe.dial.r * 1.2,
    );
    Widget target(String label) => Semantics(
      button: true,
      label: label,
      excludeSemantics: true,
      onTap: widget.onUnlock,
      child: Tooltip(
        message: '다이얼을 돌려 금고 열기',
        child: GestureDetector(
          behavior: HitTestBehavior.opaque,
          onTap: widget.onUnlock,
          child: const MouseRegion(cursor: SystemMouseCursors.click),
        ),
      ),
    );
    return [
      // The door frame beside the sticker panel opens the safe too, but taps
      // on decorations themselves reach the stickers (long-press memo).
      Positioned.fromRect(rect: dial, child: target('금고 열기')),
      if (widget.door == null)
        Positioned.fromRect(rect: panel, child: target('금고 열기')),
    ];
  }
}

/// Diaries standing on the safe's two shelves, three per shelf, paged when
/// there are more. The last slot makes a new diary.
class _Shelves extends StatelessWidget {
  const _Shelves({
    required this.books,
    required this.scale,
    required this.page,
    required this.onPage,
    required this.onOpenBook,
    required this.onNewBook,
  });
  final List<Map<String, dynamic>> books;
  final double scale;
  final int page;
  final ValueChanged<int> onPage;
  final ValueChanged<String>? onOpenBook;
  final VoidCallback? onNewBook;

  static const perShelf = 3, perPage = perShelf * 2;

  @override
  Widget build(BuildContext context) {
    final slots = <Object>[...books, if (books.length < 25) 'new'];
    final pages = math.max(1, (slots.length / perPage).ceil());
    final current = page.clamp(0, pages - 1);
    final visible = slots.skip(current * perPage).take(perPage).toList();
    final s = scale;
    var swipeDistance = 0.0;
    final swipeEnabled = pages > 1 && onOpenBook != null;
    return GestureDetector(
      behavior: HitTestBehavior.translucent,
      onHorizontalDragStart: swipeEnabled ? (_) => swipeDistance = 0 : null,
      onHorizontalDragUpdate: swipeEnabled
          ? (details) => swipeDistance += details.delta.dx
          : null,
      onHorizontalDragEnd: !swipeEnabled
          ? null
          : (details) {
              final speed = details.primaryVelocity ?? 0;
              if (swipeDistance.abs() < 28 && speed.abs() < 150) return;
              final direction = swipeDistance.abs() >= 28
                  ? swipeDistance
                  : speed;
              final next = current + (direction < 0 ? 1 : -1);
              if (next >= 0 && next < pages) onPage(next);
            },
      child: Stack(
        clipBehavior: Clip.hardEdge,
        children: [
          for (var i = 0; i < visible.length; i++) _slot(visible[i], i, s),
          if (pages > 1) ...[
            if (current > 0)
              Align(
                alignment: Alignment.centerLeft,
                child: _arrow(
                  Icons.chevron_left,
                  '이전 칸',
                  () => onPage(current - 1),
                ),
              ),
            if (current < pages - 1)
              Align(
                alignment: Alignment.centerRight,
                child: _arrow(
                  Icons.chevron_right,
                  '다음 칸',
                  () => onPage(current + 1),
                ),
              ),
          ],
        ],
      ),
    );
  }

  Widget _arrow(IconData icon, String label, VoidCallback onTap) => IconButton(
    tooltip: label,
    onPressed: onTap,
    style: IconButton.styleFrom(
      backgroundColor: const Color(0xcc1c2529),
      foregroundColor: Colors.white,
    ),
    icon: Icon(icon),
  );

  Widget _slot(Object slot, int index, double s) {
    final shelf = _Safe.shelves[index ~/ perShelf];
    final column = index % perShelf;
    // The open door (and its locking bolts) covers the cavity up to about
    // x = 0.13, so the shelf grid starts to the right of it.
    const start = .15, end = .97, gap = .04;
    final width = (end - start - gap * (perShelf - 1)) / perShelf;
    final height = math.min(width / .7, shelf.ceiling - shelf.floor - .06);
    final bookWidth = height * .7;
    final x = start + column * (width + gap) + (width - bookWidth) / 2;
    final rect = Rect.fromLTWH(
      x * s,
      (_Safe.doorHeight - shelf.floor - height) * s,
      bookWidth * s,
      height * s,
    );
    if (slot == 'new') {
      return Positioned.fromRect(
        rect: rect,
        child: Semantics(
          button: true,
          excludeSemantics: true,
          label: '새 다이어리 만들기',
          child: Tooltip(
            message: '새 다이어리 만들기',
            child: InkWell(
              onTap: onNewBook,
              borderRadius: BorderRadius.circular(8),
              child: DecoratedBox(
                decoration: BoxDecoration(
                  borderRadius: BorderRadius.circular(8),
                  border: Border.all(
                    color: const Color(0x99d9e2e6),
                    width: 1.5,
                  ),
                  color: const Color(0x22ffffff),
                ),
                child: const Center(
                  child: Icon(Icons.add, color: Color(0xffd9e2e6)),
                ),
              ),
            ),
          ),
        ),
      );
    }
    final book = slot as Map<String, dynamic>;
    final title =
        book['title'] as String? ?? NotebookViewModel.defaultCoverTitle;
    return Positioned.fromRect(
      rect: rect,
      child: Semantics(
        button: true,
        excludeSemantics: true,
        label: '$title 꺼내기',
        onTap: onOpenBook == null
            ? null
            : () => onOpenBook!(book['id'] as String? ?? ''),
        child: GestureDetector(
          onTap: onOpenBook == null
              ? null
              : () => onOpenBook!(book['id'] as String? ?? ''),
          child: MouseRegion(
            cursor: onOpenBook == null
                ? MouseCursor.defer
                : SystemMouseCursors.click,
            child: FittedBox(
              child: SizedBox(
                width: 280,
                height: 400,
                child: DiaryCover(
                  title: title,
                  hint: '꺼내 보기',
                  design: book['design'] as String?,
                ),
              ),
            ),
          ),
        ),
      ),
    );
  }
}

/// Stickers and polaroids on the safe door, edited in place.
class SafeDoorBoard extends StatelessWidget {
  const SafeDoorBoard({super.key, required this.document, required this.model});
  final NotebookDocument document;
  final NotebookViewModel model;

  @override
  Widget build(BuildContext context) => BookBoard(
    document: document,
    model: model,
    cabinet: true,
    strength: .3,
    light: const Offset(-.3, -.4),
  );
}
