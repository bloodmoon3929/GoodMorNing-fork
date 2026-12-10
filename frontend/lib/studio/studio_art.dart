import 'dart:math' as math;

import 'package:material_ui/material_ui.dart';

import 'studio_shell.dart';

/// Shared palette for the diary hardcover and the safe.
const diaryLeather = Color(0xff2f5d57);
const diaryLeatherDark = Color(0xff22443f);
const diaryPaper = Color(0xfffffaf0);
const _brass = [Color(0xfff3dca0), Color(0xffc9a45c), Color(0xff8e6d32)];

/// Colours of one diary cover design. The server keeps the same names
/// (diaries.cover_design).
class CoverPalette {
  const CoverPalette(
    this.label, {
    required this.leather,
    required this.spine,
    required this.band,
  });
  final String label;

  /// Light, base and dark leather, top-left to bottom-right.
  final List<Color> leather;
  final List<Color> spine;
  final Color band;

  Color get base => leather[1];
  Color get dark => leather[2];
}

const defaultCoverDesign = 'forest';
const coverPalettes = <String, CoverPalette>{
  'forest': CoverPalette(
    '숲 초록',
    leather: [Color(0xff3e766d), diaryLeather, diaryLeatherDark],
    spine: [Color(0xff1b3631), Color(0xff2a524b), Color(0xff1d3a35)],
    band: studioAccent,
  ),
  'berry': CoverPalette(
    '베리',
    leather: [Color(0xffa4475c), Color(0xff8a3248), Color(0xff60202f)],
    spine: [Color(0xff4c1724), Color(0xff6e2a3b), Color(0xff521a28)],
    band: Color(0xffd9a441),
  ),
  'navy': CoverPalette(
    '밤하늘',
    leather: [Color(0xff3f5d8a), Color(0xff2c4570), Color(0xff1c2d4d)],
    spine: [Color(0xff15223b), Color(0xff263c63), Color(0xff182742)],
    band: Color(0xffd6a640),
  ),
  'kraft': CoverPalette(
    '크라프트',
    leather: [Color(0xffcfae84), Color(0xffb08a5c), Color(0xff8a6a43)],
    spine: [Color(0xff6e5232), Color(0xff94734b), Color(0xff735637)],
    band: Color(0xff2f5d57),
  ),
  'lavender': CoverPalette(
    '라벤더',
    leather: [Color(0xffa592cc), Color(0xff8370b3), Color(0xff5f4f8f)],
    spine: [Color(0xff4a3d73), Color(0xff6a5a9c), Color(0xff4f4279)],
    band: Color(0xffe8a3b8),
  ),
};

CoverPalette coverPalette(String? design) =>
    coverPalettes[design] ?? coverPalettes[defaultCoverDesign]!;

/// Closed diary: leather hardcover over a visible block of pages.
class DiaryCover extends StatelessWidget {
  const DiaryCover({
    super.key,
    this.title = '나의 수집 다이어리',
    this.hint,
    this.onTitleTap,
    this.onOpen,
    this.design,
  });
  final String title;
  final String? hint, design;
  final VoidCallback? onTitleTap, onOpen;

  @override
  Widget build(BuildContext context) => LayoutBuilder(
    builder: (context, size) {
      final w = size.maxWidth, h = size.maxHeight;
      final spine = math.max(22.0, w * .13);
      final palette = coverPalette(design);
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
                gradient: LinearGradient(
                  begin: Alignment.topLeft,
                  end: Alignment.bottomRight,
                  colors: palette.leather,
                ),
                boxShadow: const [
                  BoxShadow(
                    color: Color(0x55203630),
                    blurRadius: 14,
                    offset: Offset(4, 9),
                  ),
                ],
              ),
              child: CustomPaint(painter: _CoverDetail(spine, palette)),
            ),
          ),
          // Elastic band.
          Positioned(
            top: -2,
            bottom: -2,
            right: w * .11,
            width: 13,
            child: DecoratedBox(
              decoration: BoxDecoration(
                gradient: LinearGradient(
                  colors: [
                    Color.lerp(palette.band, Colors.black, .35)!,
                    palette.band,
                    Color.lerp(palette.band, Colors.black, .35)!,
                  ],
                ),
                boxShadow: const [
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
            child: _Label(
              title: title,
              hint: hint,
              onTitleTap: onTitleTap,
              accent: palette.base,
            ),
          ),
          if (onOpen != null)
            Positioned(
              left: spine + 12,
              right: w * .11 + 20,
              bottom: 24,
              child: Center(
                child: Semantics(
                  button: true,
                  label: '$title 펼치기',
                  excludeSemantics: true,
                  onTap: onOpen,
                  child: TextButton(
                    onPressed: onOpen,
                    style: TextButton.styleFrom(
                      foregroundColor: const Color(0xffffedcc),
                      backgroundColor: palette.dark,
                      padding: const EdgeInsets.symmetric(horizontal: 14),
                    ),
                    child: const Text('펼치기'),
                  ),
                ),
              ),
            ),
        ],
      );
    },
  );
}

/// Back of the closed diary, shown after turning past the last page: the
/// cover mirrored so the spine sits on the right, with ways to add a page or
/// go back.
class DiaryBackCover extends StatelessWidget {
  const DiaryBackCover({
    super.key,
    required this.title,
    this.onAddPage,
    this.onBack,
    this.design,
  });
  final String title;
  final String? design;
  final VoidCallback? onAddPage, onBack;

  @override
  Widget build(BuildContext context) => LayoutBuilder(
    builder: (context, size) {
      final w = size.maxWidth;
      final palette = coverPalette(design);
      final spine = math.max(22.0, w * .13);
      return Stack(
        clipBehavior: Clip.none,
        children: [
          Positioned(
            left: -7,
            top: 6,
            right: spine,
            bottom: -7,
            child: Transform.flip(
              flipX: true,
              child: const CustomPaint(painter: _PageBlock()),
            ),
          ),
          Positioned.fill(
            child: Transform.flip(
              flipX: true,
              child: DecoratedBox(
                decoration: BoxDecoration(
                  borderRadius: const BorderRadius.horizontal(
                    left: Radius.circular(7),
                    right: Radius.circular(16),
                  ),
                  gradient: LinearGradient(
                    begin: Alignment.topLeft,
                    end: Alignment.bottomRight,
                    colors: palette.leather,
                  ),
                  boxShadow: const [
                    BoxShadow(
                      color: Color(0x55203630),
                      blurRadius: 14,
                      offset: Offset(-4, 9),
                    ),
                  ],
                ),
                child: CustomPaint(painter: _CoverDetail(spine, palette)),
              ),
            ),
          ),
          Positioned(
            left: 18,
            right: spine + 18,
            top: 0,
            bottom: 0,
            child: Column(
              mainAxisAlignment: MainAxisAlignment.center,
              children: [
                const Icon(
                  Icons.auto_stories_rounded,
                  size: 30,
                  color: Color(0xfff3dca0),
                ),
                const SizedBox(height: 10),
                Text(
                  title,
                  textAlign: TextAlign.center,
                  maxLines: 2,
                  overflow: TextOverflow.ellipsis,
                  style: const TextStyle(
                    color: Color(0xfff6ead2),
                    fontSize: 17,
                    fontWeight: FontWeight.w700,
                  ),
                ),
                const SizedBox(height: 6),
                const Text(
                  '마지막 장까지 다 봤어요',
                  textAlign: TextAlign.center,
                  style: TextStyle(color: Color(0xffd5e4de), fontSize: 13),
                ),
                const SizedBox(height: 18),
                if (onAddPage != null)
                  FilledButton.icon(
                    onPressed: onAddPage,
                    style: FilledButton.styleFrom(
                      backgroundColor: const Color(0xfff6ead2),
                      foregroundColor: palette.dark,
                    ),
                    icon: const Icon(Icons.note_add_outlined, size: 18),
                    label: const Text('새 장 추가'),
                  ),
                if (onBack != null)
                  TextButton.icon(
                    onPressed: onBack,
                    style: TextButton.styleFrom(
                      foregroundColor: const Color(0xffffedcc),
                    ),
                    icon: const Icon(Icons.turn_right, size: 18),
                    label: const Text('마지막 장으로'),
                  ),
              ],
            ),
          ),
        ],
      );
    },
  );
}

class _Label extends StatelessWidget {
  const _Label({
    required this.title,
    this.hint,
    this.onTitleTap,
    this.accent = diaryLeather,
  });
  final String title;
  final String? hint;
  final VoidCallback? onTitleTap;
  final Color accent;

  @override
  Widget build(BuildContext context) {
    final label = Container(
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
            Icon(Icons.auto_stories_rounded, size: 26, color: accent),
            const SizedBox(height: 6),
            Text(
              title,
              textAlign: TextAlign.center,
              maxLines: 3,
              overflow: TextOverflow.ellipsis,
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
    );
    return Column(
      mainAxisSize: MainAxisSize.min,
      children: [
        if (onTitleTap == null)
          label
        else
          Semantics(
            button: true,
            label: '$title 이름 바꾸기',
            onTap: onTitleTap,
            excludeSemantics: true,
            child: InkWell(
              onTap: onTitleTap,
              borderRadius: BorderRadius.circular(9),
              child: label,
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
}

class _CoverDetail extends CustomPainter {
  const _CoverDetail(this.spine, this.palette);
  final double spine;
  final CoverPalette palette;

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
        ..shader = LinearGradient(
          colors: palette.spine,
          stops: const [0, .55, 1],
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
  bool shouldRepaint(_CoverDetail oldDelegate) =>
      oldDelegate.spine != spine || oldDelegate.palette != palette;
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

/// Open diary: hardcover edge, stacked paper and a ring binding. A [left]
/// page mirrors the frame so its binding edge faces the spine on the right.
class DiaryPageFrame extends StatelessWidget {
  const DiaryPageFrame({
    super.key,
    required this.paper,
    required this.child,
    this.rings = true,
    this.left = false,
  });
  final bool rings, left;
  final Color paper;
  final Widget child;

  @override
  Widget build(BuildContext context) => DecoratedBox(
    decoration: BoxDecoration(
      gradient: LinearGradient(
        begin: left ? Alignment.topRight : Alignment.topLeft,
        end: left ? Alignment.bottomLeft : Alignment.bottomRight,
        colors: const [Color(0xff3e766d), diaryLeather, diaryLeatherDark],
      ),
      borderRadius: left
          ? const BorderRadius.horizontal(
              left: Radius.circular(14),
              right: Radius.circular(4),
            )
          : const BorderRadius.horizontal(
              left: Radius.circular(4),
              right: Radius.circular(14),
            ),
      boxShadow: const [
        BoxShadow(
          color: Color(0x44203630),
          offset: Offset(2, 6),
          blurRadius: 10,
        ),
      ],
    ),
    child: Padding(
      padding: left
          ? const EdgeInsets.fromLTRB(8, 8, 4, 8)
          : const EdgeInsets.fromLTRB(4, 8, 8, 8),
      child: Stack(
        fit: StackFit.expand,
        children: [
          // Paper stack under the current page, fanning toward the fore-edge.
          for (final shift in const [4.0, 2.0])
            Positioned.fill(
              left: left ? 0 : shift,
              right: left ? shift : 0,
              top: shift,
              child: DecoratedBox(
                decoration: BoxDecoration(
                  color: Color.lerp(paper, const Color(0xffd9c9a6), .5),
                  borderRadius: BorderRadius.circular(8),
                ),
              ),
            ),
          Positioned.fill(
            right: left ? 0 : 4,
            left: left ? 4 : 0,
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
                    IgnorePointer(
                      child: Align(
                        alignment: left
                            ? Alignment.centerRight
                            : Alignment.centerLeft,
                        child: SizedBox(
                          width: 34,
                          height: double.infinity,
                          child: DecoratedBox(
                            decoration: BoxDecoration(
                              gradient: LinearGradient(
                                begin: left
                                    ? Alignment.centerRight
                                    : Alignment.centerLeft,
                                end: left
                                    ? Alignment.centerLeft
                                    : Alignment.centerRight,
                                colors: const [
                                  Color(0x383d2a10),
                                  Color(0x003d2a10),
                                ],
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
          if (rings)
            Positioned(
              left: left ? null : -9,
              right: left ? -9 : null,
              top: 0,
              bottom: 0,
              width: 20,
              child: const IgnorePointer(child: CustomPaint(painter: _Rings())),
            ),
        ],
      ),
    ),
  );
}

/// Inside of the front cover: leather turned over the board with marbled
/// endpaper and an ex-libris label carrying the diary's [title].
class DiaryCoverLining extends StatelessWidget {
  const DiaryCoverLining({super.key, required this.title, this.design});
  final String title;
  final String? design;

  @override
  Widget build(BuildContext context) => DecoratedBox(
    decoration: BoxDecoration(
      gradient: LinearGradient(
        begin: Alignment.topRight,
        end: Alignment.bottomLeft,
        colors: coverPalette(design).leather,
      ),
      borderRadius: BorderRadius.horizontal(
        left: Radius.circular(14),
        right: Radius.circular(4),
      ),
      boxShadow: [
        BoxShadow(
          color: Color(0x44203630),
          offset: Offset(2, 6),
          blurRadius: 10,
        ),
      ],
    ),
    child: Padding(
      padding: const EdgeInsets.fromLTRB(14, 14, 8, 14),
      child: DecoratedBox(
        decoration: BoxDecoration(
          borderRadius: BorderRadius.circular(6),
          gradient: const LinearGradient(
            begin: Alignment.topLeft,
            end: Alignment.bottomRight,
            colors: [Color(0xffe8dcc4), Color(0xfff3ead6), Color(0xffe1d2b4)],
          ),
        ),
        child: Center(
          child: FractionallySizedBox(
            widthFactor: .62,
            child: AspectRatio(
              aspectRatio: 1.3,
              child: Container(
                padding: const EdgeInsets.all(10),
                decoration: BoxDecoration(
                  color: const Color(0xfffffaf0),
                  borderRadius: BorderRadius.circular(6),
                  border: Border.all(
                    color: const Color(0xffb59a6a),
                    width: 1.5,
                  ),
                ),
                child: Column(
                  mainAxisAlignment: MainAxisAlignment.center,
                  children: [
                    const Text(
                      'EX LIBRIS',
                      style: TextStyle(
                        fontSize: 10,
                        letterSpacing: 2,
                        color: Color(0xff8a6d3b),
                      ),
                    ),
                    const SizedBox(height: 6),
                    Flexible(
                      child: FittedBox(
                        fit: BoxFit.scaleDown,
                        child: Text(
                          title,
                          style: const TextStyle(
                            fontWeight: FontWeight.w700,
                            color: Color(0xff3b3a46),
                          ),
                        ),
                      ),
                    ),
                  ],
                ),
              ),
            ),
          ),
        ),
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
