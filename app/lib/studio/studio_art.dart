import 'dart:math' as math;

import 'package:material_ui/material_ui.dart';

import 'studio_shell.dart';

/// Shared palette for the diary hardcover and the safe.
const diaryLeather = Color(0xff2f5d57);
const diaryLeatherDark = Color(0xff22443f);
const diaryPaper = Color(0xfffffaf0);
const _brass = [Color(0xfff3dca0), Color(0xffc9a45c), Color(0xff8e6d32)];

Color _shade(Color color, double amount) {
  final hsl = HSLColor.fromColor(color);
  return hsl.withLightness((hsl.lightness + amount).clamp(0.0, 1.0)).toColor();
}

/// Closed diary: leather hardcover over a visible block of pages.
class DiaryCover extends StatelessWidget {
  const DiaryCover({super.key, this.title = '나의 수집 다이어리', this.hint});
  final String title;
  final String? hint;

  @override
  Widget build(BuildContext context) => LayoutBuilder(
    builder: (context, size) {
      final w = size.maxWidth, h = size.maxHeight;
      final spine = math.max(22.0, w * .13);
      return Stack(
        clipBehavior: Clip.none,
        children: [
          // Page block peeking out on the right and bottom.
          Positioned(
            left: spine,
            top: 6,
            right: -7,
            bottom: -7,
            child: const CustomPaint(painter: _PageBlock()),
          ),
          Positioned.fill(
            child: DecoratedBox(
              decoration: BoxDecoration(
                borderRadius: const BorderRadius.horizontal(
                  left: Radius.circular(7),
                  right: Radius.circular(16),
                ),
                gradient: const LinearGradient(
                  begin: Alignment.topLeft,
                  end: Alignment.bottomRight,
                  colors: [Color(0xff3e766d), diaryLeather, diaryLeatherDark],
                ),
                boxShadow: const [
                  BoxShadow(
                    color: Color(0x55203630),
                    blurRadius: 14,
                    offset: Offset(4, 9),
                  ),
                ],
              ),
              child: CustomPaint(painter: _CoverDetail(spine)),
            ),
          ),
          // Elastic band.
          Positioned(
            top: -2,
            bottom: -2,
            right: w * .11,
            width: 13,
            child: const DecoratedBox(
              decoration: BoxDecoration(
                gradient: LinearGradient(
                  colors: [Color(0xff8f3a08), studioAccent, Color(0xff8f3a08)],
                ),
                boxShadow: [
                  BoxShadow(
                    color: Color(0x44000000),
                    blurRadius: 3,
                    offset: Offset(2, 0),
                  ),
                ],
              ),
            ),
          ),
          // Ribbon bookmark.
          Positioned(
            left: spine + 18,
            bottom: -24,
            width: 14,
            height: 40,
            child: const CustomPaint(painter: _Ribbon()),
          ),
          Positioned(
            left: spine + 14,
            right: w * .11 + 26,
            top: h * .24,
            child: _Label(title: title, hint: hint),
          ),
        ],
      );
    },
  );
}

class _Label extends StatelessWidget {
  const _Label({required this.title, this.hint});
  final String title;
  final String? hint;

  @override
  Widget build(BuildContext context) => Column(
    mainAxisSize: MainAxisSize.min,
    children: [
      Container(
        padding: const EdgeInsets.all(4),
        decoration: BoxDecoration(
          color: const Color(0xfff6ead2),
          borderRadius: BorderRadius.circular(9),
          boxShadow: const [
            BoxShadow(
              color: Color(0x55000000),
              blurRadius: 4,
              offset: Offset(0, 2),
            ),
          ],
        ),
        child: Container(
          width: double.infinity,
          padding: const EdgeInsets.symmetric(horizontal: 10, vertical: 14),
          decoration: BoxDecoration(
            border: Border.all(color: const Color(0xffb89a68), width: 1.2),
            borderRadius: BorderRadius.circular(6),
          ),
          child: Column(
            mainAxisSize: MainAxisSize.min,
            children: [
              const Icon(
                Icons.auto_stories_rounded,
                size: 26,
                color: diaryLeather,
              ),
              const SizedBox(height: 6),
              Text(
                title,
                textAlign: TextAlign.center,
                style: const TextStyle(
                  fontSize: 19,
                  fontWeight: FontWeight.w700,
                  color: studioInk,
                  height: 1.25,
                ),
              ),
              const SizedBox(height: 4),
              Container(width: 36, height: 1.5, color: const Color(0xffb89a68)),
            ],
          ),
        ),
      ),
      if (hint != null) ...[
        const SizedBox(height: 14),
        Text(
          hint!,
          style: const TextStyle(
            color: Color(0xfff3e3c4),
            fontSize: 13,
            fontWeight: FontWeight.w700,
            letterSpacing: .5,
          ),
        ),
      ],
    ],
  );
}

class _CoverDetail extends CustomPainter {
  const _CoverDetail(this.spine);
  final double spine;

  @override
  void paint(Canvas canvas, Size size) {
    // Spine band with raised ridges.
    final spineRect = Rect.fromLTWH(0, 0, spine, size.height);
    canvas.drawRRect(
      RRect.fromRectAndCorners(
        spineRect,
        topLeft: const Radius.circular(7),
        bottomLeft: const Radius.circular(7),
      ),
      Paint()
        ..shader = const LinearGradient(
          colors: [Color(0xff1b3631), Color(0xff2a524b), Color(0xff1d3a35)],
          stops: [0, .55, 1],
        ).createShader(spineRect),
    );
    final ridge = Paint()
      ..color = const Color(0x55f3dca0)
      ..strokeWidth = 1.4;
    for (final y in [
      size.height * .12,
      size.height * .14,
      size.height * .86,
      size.height * .88,
    ]) {
      canvas.drawLine(Offset(4, y), Offset(spine - 4, y), ridge);
    }
    canvas.drawLine(
      Offset(spine, 0),
      Offset(spine, size.height),
      Paint()
        ..color = const Color(0x66000000)
        ..strokeWidth = 2,
    );
    // Stitching around the front board.
    final stitch = Paint()
      ..color = const Color(0x99f3e3c4)
      ..strokeWidth = 1.3
      ..style = PaintingStyle.stroke;
    final border = RRect.fromRectAndRadius(
      Rect.fromLTRB(spine + 9, 9, size.width - 9, size.height - 9),
      const Radius.circular(10),
    );
    final path = Path()..addRRect(border);
    for (final metric in path.computeMetrics()) {
      for (double d = 0; d < metric.length; d += 9) {
        canvas.drawPath(metric.extractPath(d, d + 5), stitch);
      }
    }
    // Brass corner guards on the open edge.
    final brass = Paint()
      ..shader = const LinearGradient(
        colors: _brass,
      ).createShader(Rect.fromLTWH(size.width - 26, 0, 26, size.height));
    const c = 24.0;
    canvas.drawPath(
      Path()
        ..moveTo(size.width - c, 0)
        ..lineTo(size.width - 14, 0)
        ..arcToPoint(Offset(size.width, 14), radius: const Radius.circular(14))
        ..lineTo(size.width, c)
        ..close(),
      brass,
    );
    canvas.drawPath(
      Path()
        ..moveTo(size.width, size.height - c)
        ..lineTo(size.width, size.height - 14)
        ..arcToPoint(
          Offset(size.width - 14, size.height),
          radius: const Radius.circular(14),
        )
        ..lineTo(size.width - c, size.height)
        ..close(),
      brass,
    );
  }

  @override
  bool shouldRepaint(_CoverDetail oldDelegate) => oldDelegate.spine != spine;
}

class _PageBlock extends CustomPainter {
  const _PageBlock();

  @override
  void paint(Canvas canvas, Size size) {
    final rect = RRect.fromRectAndRadius(
      Offset.zero & size,
      const Radius.circular(10),
    );
    canvas.drawRRect(rect, Paint()..color = const Color(0xffeee2c8));
    final line = Paint()
      ..color = const Color(0x40a08560)
      ..strokeWidth = .8;
    for (double i = 2; i < 7; i += 1.6) {
      canvas.drawLine(
        Offset(size.width - i, 12),
        Offset(size.width - i, size.height - 10),
        line,
      );
      canvas.drawLine(
        Offset(12, size.height - i),
        Offset(size.width - 10, size.height - i),
        line,
      );
    }
  }

  @override
  bool shouldRepaint(_PageBlock oldDelegate) => false;
}

class _Ribbon extends CustomPainter {
  const _Ribbon();

  @override
  void paint(Canvas canvas, Size size) {
    final path = Path()
      ..lineTo(size.width, 0)
      ..lineTo(size.width, size.height)
      ..lineTo(size.width / 2, size.height - 6)
      ..lineTo(0, size.height)
      ..close();
    canvas.drawPath(
      path,
      Paint()
        ..shader = const LinearGradient(
          colors: [Color(0xff9b2c2c), Color(0xffc24848), Color(0xff9b2c2c)],
        ).createShader(Offset.zero & size),
    );
  }

  @override
  bool shouldRepaint(_Ribbon oldDelegate) => false;
}

/// Open diary: hardcover edge, stacked paper and a ring binding.
class DiaryPageFrame extends StatelessWidget {
  const DiaryPageFrame({super.key, required this.paper, required this.child});
  final Color paper;
  final Widget child;

  @override
  Widget build(BuildContext context) => DecoratedBox(
    decoration: BoxDecoration(
      gradient: const LinearGradient(
        begin: Alignment.topLeft,
        end: Alignment.bottomRight,
        colors: [Color(0xff3e766d), diaryLeather, diaryLeatherDark],
      ),
      borderRadius: BorderRadius.circular(14),
      boxShadow: const [
        BoxShadow(
          color: Color(0x44203630),
          offset: Offset(2, 6),
          blurRadius: 10,
        ),
      ],
    ),
    child: Padding(
      padding: const EdgeInsets.fromLTRB(12, 8, 8, 8),
      child: Stack(
        fit: StackFit.expand,
        children: [
          // Paper stack under the current page.
          for (final shift in const [4.0, 2.0])
            Positioned.fill(
              left: shift,
              top: shift,
              child: DecoratedBox(
                decoration: BoxDecoration(
                  color: Color.lerp(paper, const Color(0xffd9c9a6), .5),
                  borderRadius: BorderRadius.circular(8),
                ),
              ),
            ),
          Positioned.fill(
            right: 4,
            bottom: 4,
            child: ClipRRect(
              borderRadius: BorderRadius.circular(8),
              child: ColoredBox(
                color: paper,
                child: Stack(
                  fit: StackFit.expand,
                  children: [
                    child,
                    // Gutter shadow next to the binding.
                    const IgnorePointer(
                      child: Align(
                        alignment: Alignment.centerLeft,
                        child: SizedBox(
                          width: 28,
                          height: double.infinity,
                          child: DecoratedBox(
                            decoration: BoxDecoration(
                              gradient: LinearGradient(
                                colors: [Color(0x2a3d2a10), Color(0x003d2a10)],
                              ),
                            ),
                          ),
                        ),
                      ),
                    ),
                  ],
                ),
              ),
            ),
          ),
          const Positioned(
            left: -9,
            top: 0,
            bottom: 0,
            width: 20,
            child: IgnorePointer(child: CustomPaint(painter: _Rings())),
          ),
        ],
      ),
    ),
  );
}

class _Rings extends CustomPainter {
  const _Rings();

  @override
  void paint(Canvas canvas, Size size) {
    final ring = Paint()
      ..style = PaintingStyle.stroke
      ..strokeWidth = 3
      ..shader = const LinearGradient(
        colors: [Color(0xff7f8a91), Color(0xffe9eef1), Color(0xff6c767c)],
      ).createShader(Offset.zero & size);
    final hole = Paint()..color = const Color(0x553d2a10);
    final count = math.max(4, (size.height / 46).floor());
    final gap = size.height / count;
    for (var i = 0; i < count; i++) {
      final y = gap * (i + .5);
      canvas.drawCircle(Offset(size.width - 3, y), 2.6, hole);
      canvas.drawRRect(
        RRect.fromRectAndRadius(
          Rect.fromCenter(
            center: Offset(size.width / 2, y),
            width: size.width - 2,
            height: 9,
          ),
          const Radius.circular(5),
        ),
        ring,
      );
    }
  }

  @override
  bool shouldRepaint(_Rings oldDelegate) => false;
}

/// Metal safe body: frame, feet, a shelf with [interior] on it, and a thick
/// [door] that swings toward the viewer by [swing] (0 closed, 1 open).
class SafeBody extends StatelessWidget {
  const SafeBody({
    super.key,
    required this.interior,
    required this.door,
    this.swing = 0,
  });
  final Widget interior, door;
  final double swing;

  static const _wall = 16.0;

  @override
  Widget build(BuildContext context) => Stack(
    clipBehavior: Clip.none,
    children: [
      for (final align in const [Alignment(-.78, 1), Alignment(.78, 1)])
        Align(
          alignment: align,
          child: Transform.translate(
            offset: const Offset(0, 12),
            child: Container(
              width: 46,
              height: 14,
              decoration: const BoxDecoration(
                color: Color(0xff1c2529),
                borderRadius: BorderRadius.vertical(bottom: Radius.circular(6)),
              ),
            ),
          ),
        ),
      Positioned.fill(
        child: DecoratedBox(
          decoration: BoxDecoration(
            borderRadius: BorderRadius.circular(22),
            gradient: const LinearGradient(
              begin: Alignment.topLeft,
              end: Alignment.bottomRight,
              colors: [Color(0xff5d6e77), Color(0xff3a4952), Color(0xff26333a)],
            ),
            border: Border.all(color: const Color(0xff1f2a30), width: 1.5),
            boxShadow: const [
              BoxShadow(
                color: Color(0x55263238),
                offset: Offset(0, 10),
                blurRadius: 16,
              ),
            ],
          ),
          child: Padding(
            padding: const EdgeInsets.all(_wall),
            child: ClipRRect(
              borderRadius: BorderRadius.circular(10),
              child: LayoutBuilder(
                builder: (context, size) {
                  final shelf = size.maxHeight * .16;
                  return DecoratedBox(
                    decoration: const BoxDecoration(
                      gradient: RadialGradient(
                        radius: 1.1,
                        colors: [Color(0xff3a4a52), Color(0xff141d22)],
                      ),
                    ),
                    child: Stack(
                      fit: StackFit.expand,
                      children: [
                        Positioned(
                          left: 0,
                          right: 0,
                          bottom: shelf - 8,
                          height: 8,
                          child: const DecoratedBox(
                            decoration: BoxDecoration(
                              gradient: LinearGradient(
                                begin: Alignment.topCenter,
                                end: Alignment.bottomCenter,
                                colors: [Color(0xff56656d), Color(0xff11191d)],
                              ),
                            ),
                          ),
                        ),
                        Positioned(
                          left: 0,
                          right: 0,
                          top: 10,
                          bottom: shelf,
                          child: Align(
                            alignment: Alignment.bottomCenter,
                            child: interior,
                          ),
                        ),
                      ],
                    ),
                  );
                },
              ),
            ),
          ),
        ),
      ),
      Positioned.fill(
        child: Padding(
          padding: const EdgeInsets.all(_wall - 4),
          child: _DoorSwing(swing: swing, child: door),
        ),
      ),
    ],
  );
}

/// Swings [child] open around its left hinge and draws the door's free edge
/// so the slab reads as thick steel rather than a flat card.
class _DoorSwing extends StatelessWidget {
  const _DoorSwing({required this.swing, required this.child});
  final double swing;
  final Widget child;

  static const _thickness = 22.0;

  @override
  Widget build(BuildContext context) {
    // Swing a little past 90° so the open door folds flat against the hinge
    // and the whole interior shows; a gentle perspective keeps it from
    // ballooning toward the viewer.
    final angle = math.pi * .53 * swing;
    final back = angle > math.pi / 2;
    return Transform(
      alignment: Alignment.centerLeft,
      transform: Matrix4.identity()
        ..setEntry(3, 2, .0005)
        ..rotateY(angle),
      child: Stack(
        clipBehavior: Clip.none,
        fit: StackFit.expand,
        children: [
          if (swing > 0)
            Positioned(
              top: 0,
              bottom: 0,
              right: -_thickness,
              width: _thickness,
              child: Transform(
                alignment: Alignment.centerLeft,
                transform: Matrix4.rotationY(-math.pi / 2),
                child: const DecoratedBox(
                  decoration: BoxDecoration(
                    gradient: LinearGradient(
                      colors: [
                        Color(0xff8a979e),
                        Color(0xff4c5a62),
                        Color(0xff2c383f),
                      ],
                    ),
                  ),
                ),
              ),
            ),
          if (back)
            const DecoratedBox(
              decoration: BoxDecoration(
                borderRadius: BorderRadius.all(Radius.circular(12)),
                gradient: LinearGradient(
                  colors: [Color(0xff4c5a62), Color(0xff6f7d85)],
                ),
              ),
            )
          else
            child,
        ],
      ),
    );
  }
}

/// Safe door face: a bevelled steel slab tinted with [color]. Stickers
/// ([board]) sit on the recessed panel; [dial] opens the safe.
class SafeDoor extends StatelessWidget {
  const SafeDoor({
    super.key,
    required this.color,
    required this.board,
    required this.dial,
  });
  final Color color;
  final Widget board;
  final Widget? dial;

  @override
  Widget build(BuildContext context) => DecoratedBox(
    // Outer bevel: light top-left, dark bottom-right edge of the slab.
    decoration: BoxDecoration(
      borderRadius: BorderRadius.circular(12),
      gradient: LinearGradient(
        begin: Alignment.topLeft,
        end: Alignment.bottomRight,
        colors: [_shade(color, .14), _shade(color, -.08), _shade(color, -.3)],
      ),
      boxShadow: const [
        BoxShadow(
          color: Color(0x88000000),
          blurRadius: 10,
          offset: Offset(3, 6),
        ),
      ],
    ),
    child: Padding(
      padding: const EdgeInsets.all(7),
      child: DecoratedBox(
        decoration: BoxDecoration(
          borderRadius: BorderRadius.circular(8),
          gradient: LinearGradient(
            begin: Alignment.topLeft,
            end: Alignment.bottomRight,
            colors: [_shade(color, .05), color, _shade(color, -.1)],
          ),
          border: Border.all(color: _shade(color, -.22), width: 1),
        ),
        child: Stack(
          fit: StackFit.expand,
          children: [
            Padding(
              padding: const EdgeInsets.fromLTRB(18, 14, 14, 14),
              child: DecoratedBox(
                decoration: BoxDecoration(
                  borderRadius: BorderRadius.circular(8),
                  border: Border.all(color: _shade(color, -.16), width: 2),
                  boxShadow: [
                    BoxShadow(
                      color: _shade(color, .12),
                      offset: const Offset(1.5, 1.5),
                    ),
                  ],
                ),
              ),
            ),
            const IgnorePointer(child: CustomPaint(painter: _Rivets())),
            for (final y in const [-.66, .66])
              Align(
                alignment: Alignment(-1.02, y),
                child: Container(
                  width: 10,
                  height: 46,
                  decoration: BoxDecoration(
                    borderRadius: BorderRadius.circular(4),
                    gradient: const LinearGradient(
                      colors: [
                        Color(0xff6c7a82),
                        Color(0xffdfe6ea),
                        Color(0xff58656c),
                      ],
                    ),
                  ),
                ),
              ),
            Padding(
              padding: const EdgeInsets.fromLTRB(22, 18, 16, 18),
              child: Row(
                crossAxisAlignment: CrossAxisAlignment.stretch,
                children: [
                  Expanded(child: board),
                  if (dial != null)
                    Padding(
                      padding: const EdgeInsets.only(left: 6, right: 4),
                      child: Center(child: dial),
                    ),
                ],
              ),
            ),
          ],
        ),
      ),
    ),
  );
}

/// The diary kept inside the safe, standing on the shelf.
class SafeDiary extends StatelessWidget {
  const SafeDiary({super.key, required this.onTap});
  final VoidCallback? onTap;

  @override
  Widget build(BuildContext context) => Semantics(
    button: true,
    label: '나의 수집 다이어리 열기',
    child: GestureDetector(
      onTap: onTap,
      child: MouseRegion(
        cursor: onTap == null ? MouseCursor.defer : SystemMouseCursors.click,
        child: LayoutBuilder(
          builder: (context, size) {
            final height = math.min(size.maxHeight * .92, 190.0);
            return SizedBox(
              height: height,
              width: height * .7,
              child: const FittedBox(
                child: SizedBox(
                  width: 280,
                  height: 400,
                  child: DiaryCover(hint: '꺼내 보기'),
                ),
              ),
            );
          },
        ),
      ),
    ),
  );
}

class _Rivets extends CustomPainter {
  const _Rivets();

  @override
  void paint(Canvas canvas, Size size) {
    const inset = 10.0;
    for (final p in [
      const Offset(inset + 4, inset),
      Offset(size.width - inset, inset),
      Offset(inset + 4, size.height - inset),
      Offset(size.width - inset, size.height - inset),
    ]) {
      canvas.drawCircle(
        p,
        3.2,
        Paint()
          ..shader = const RadialGradient(
            center: Alignment(-.4, -.4),
            colors: [Color(0xfff2f5f7), Color(0xff7d8a91)],
          ).createShader(Rect.fromCircle(center: p, radius: 3.2)),
      );
    }
  }

  @override
  bool shouldRepaint(_Rivets oldDelegate) => false;
}

/// Combination dial with a handle; tapping it opens the safe.
class SafeDial extends StatelessWidget {
  const SafeDial({super.key, required this.onTap, this.turn = 0});
  final VoidCallback? onTap;
  final double turn;

  @override
  Widget build(BuildContext context) => Tooltip(
    message: '금고 열기',
    child: Semantics(
      button: true,
      label: '금고 열기',
      child: GestureDetector(
        onTap: onTap,
        child: MouseRegion(
          cursor: onTap == null ? MouseCursor.defer : SystemMouseCursors.click,
          child: Column(
            mainAxisSize: MainAxisSize.min,
            children: [
              const Icon(
                Icons.arrow_drop_down_rounded,
                size: 14,
                color: Color(0xff1f2a30),
              ),
              SizedBox.square(
                dimension: 46,
                child: Transform.rotate(
                  angle: turn * math.pi * 2,
                  child: const CustomPaint(painter: _DialFace()),
                ),
              ),
              const SizedBox(height: 12),
              SizedBox.square(
                dimension: 28,
                child: Transform.rotate(
                  angle: turn * math.pi / 2,
                  child: const CustomPaint(painter: _Handle()),
                ),
              ),
            ],
          ),
        ),
      ),
    ),
  );
}

class _DialFace extends CustomPainter {
  const _DialFace();

  @override
  void paint(Canvas canvas, Size size) {
    final c = size.center(Offset.zero);
    final r = size.shortestSide / 2;
    canvas.drawCircle(
      c + const Offset(1.5, 2.5),
      r,
      Paint()..color = const Color(0x44000000),
    );
    canvas.drawCircle(
      c,
      r,
      Paint()
        ..shader = const SweepGradient(
          colors: [
            Color(0xffc9d2d7),
            Color(0xff7e8b92),
            Color(0xffeef2f4),
            Color(0xff7e8b92),
            Color(0xffc9d2d7),
          ],
        ).createShader(Rect.fromCircle(center: c, radius: r)),
    );
    canvas.drawCircle(c, r * .78, Paint()..color = const Color(0xff2b383f));
    final tick = Paint()..color = const Color(0xffdfe6ea);
    for (var i = 0; i < 40; i++) {
      final a = i / 40 * math.pi * 2;
      final long = i % 5 == 0;
      tick.strokeWidth = long ? 1.6 : .9;
      final dir = Offset(math.sin(a), -math.cos(a));
      canvas.drawLine(
        c + dir * r * (long ? .56 : .64),
        c + dir * r * .74,
        tick,
      );
    }
    canvas.drawCircle(
      c,
      r * .34,
      Paint()
        ..shader = const RadialGradient(
          center: Alignment(-.35, -.35),
          colors: [Color(0xffeef2f4), Color(0xff6e7b82)],
        ).createShader(Rect.fromCircle(center: c, radius: r * .34)),
    );
  }

  @override
  bool shouldRepaint(_DialFace oldDelegate) => false;
}

class _Handle extends CustomPainter {
  const _Handle();

  @override
  void paint(Canvas canvas, Size size) {
    final c = size.center(Offset.zero);
    final r = size.shortestSide / 2;
    final metal = Paint()
      ..strokeCap = StrokeCap.round
      ..strokeWidth = 5
      ..shader = const LinearGradient(
        colors: [Color(0xffeef2f4), Color(0xff6e7b82)],
      ).createShader(Rect.fromCircle(center: c, radius: r));
    for (var i = 0; i < 3; i++) {
      final a = i / 3 * math.pi * 2 - math.pi / 2;
      final end = c + Offset(math.cos(a), math.sin(a)) * (r - 5);
      canvas.drawLine(c, end, metal);
      canvas.drawCircle(end, 4.5, Paint()..color = const Color(0xff2b383f));
    }
    canvas.drawCircle(c, 7, Paint()..color = const Color(0xff2b383f));
    canvas.drawCircle(c, 4, Paint()..color = const Color(0xffc9d2d7));
  }

  @override
  bool shouldRepaint(_Handle oldDelegate) => false;
}
