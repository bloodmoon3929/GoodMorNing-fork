import 'dart:math' as math;

import 'package:flutter/services.dart';
import 'package:material_ui/material_ui.dart';
import 'package:http/http.dart' as http;

import '../api.dart';
import 'notebook_model.dart';
import 'notebook_repository.dart';
import 'notebook_view_model.dart';
import 'studio_art.dart';

class NotebookImage extends StatefulWidget {
  const NotebookImage({
    super.key,
    required this.ref,
    this.fit = BoxFit.contain,
  });
  final Object? ref;
  final BoxFit fit;

  @override
  State<NotebookImage> createState() => _NotebookImageState();
}

class _NotebookImageState extends State<NotebookImage> {
  String? _path;
  Future<Uint8List>? _bytes;

  @override
  void initState() {
    super.initState();
    _sync();
  }

  @override
  void didUpdateWidget(NotebookImage oldWidget) {
    super.didUpdateWidget(oldWidget);
    _sync();
  }

  void _sync() {
    final ref = widget.ref;
    final publicImage = ref is Map ? ref['public_image'] : null;
    final path =
        publicImage is String &&
            publicImage.startsWith('/api/collectors/diaries/')
        ? publicImage
        : NotebookRepository.thumbnailPath(ref);
    if (path == _path) return;
    _path = path;
    _bytes = path == null
        ? null
        : publicImage == path
        ? _publicBytes(path)
        : Api.image(path);
  }

  Future<Uint8List> _publicBytes(String path) async {
    if (Api.demo) return Api.image(path);
    final response = await http
        .get(Api.uri(path), headers: Api.headers)
        .timeout(const Duration(seconds: 15));
    if (response.statusCode != 200) throw Exception('공개 사진을 불러오지 못했어요.');
    return response.bodyBytes;
  }

  @override
  Widget build(BuildContext context) {
    if (widget.ref is String && (widget.ref as String).startsWith('assets/')) {
      return Image.asset(widget.ref as String, fit: widget.fit);
    }
    return FutureBuilder<Uint8List>(
      future: _bytes,
      builder: (context, snapshot) => snapshot.hasData
          ? Image.memory(snapshot.data!, fit: widget.fit, gaplessPlayback: true)
          : Icon(
              snapshot.hasError
                  ? Icons.broken_image_outlined
                  : Icons.image_outlined,
            ),
    );
  }
}

class BookBoard extends StatelessWidget {
  const BookBoard({
    super.key,
    required this.document,
    this.model,
    this.light = Offset.zero,
    this.strength = 0,
    this.cabinet = false,
    this.showHint = true,
    this.onItemTap,
  });

  final NotebookDocument document;
  final NotebookViewModel? model;
  final Offset light;
  final double strength;
  final bool cabinet;

  /// Shows the "decorate this page" hint on an empty page.
  final bool showHint;

  /// Called when a placed item is tapped outside edit mode.
  final void Function(Map<String, dynamic> item, bool photo)? onItemTap;

  @override
  Widget build(BuildContext context) {
    final paper = document.data['paperStyle'] as Map? ?? {};
    final background = switch (paper['color']) {
      'mint' => const Color(0xffeaf4ef),
      'sky' => const Color(0xffeef5ff),
      'rose' => const Color(0xfff5e9ed),
      _ => diaryPaper,
    };
    final editing = model?.editing ?? false;
    final photos = document.photos;
    final items = document.items;
    final legacyPhoto = document.data['photo'];
    final content = CustomPaint(
      painter: cabinet
          ? null
          : _PaperLines(paper['pattern'] as String? ?? 'scrap'),
      child: LayoutBuilder(
        builder: (context, constraints) {
          final w = constraints.maxWidth, h = constraints.maxHeight;
          Widget placement(Map<String, dynamic> item, int i, bool photo) {
            final x = (item['x'] as num? ?? 15) / 100;
            final y = (item['y'] as num? ?? 20) / 100;
            final size = ((item['size'] as num? ?? 25) / 100).clamp(.1, .92);
            final angle =
                (item['rotation'] as num? ?? 0).toDouble() * math.pi / 180;
            final reach = math.cos(angle).abs() + math.sin(angle).abs();
            final width = math
                .min(
                  math.min(w * size, h * (photo ? .58 : .62)),
                  (math.min(w, h) - 12) / reach,
                )
                .clamp(1.0, double.infinity);
            final margin = (reach - 1) * width / 2 + 5;
            final right = math.max(margin, w - width - margin);
            // Polaroids are taller than wide (thick bottom border).
            final bottom = math.max(
              margin,
              h - width * (photo ? 1.3 : 1) - margin,
            );
            final picked =
                editing &&
                model?.selection == i &&
                model?.photoSelected == photo;
            final ref = photo
                ? item['file'] ??
                      switch (item['source']) {
                        'theater' => 'assets/samples/theater.jpg',
                        'photozone' => 'assets/samples/photozone.jpg',
                        _ => 'assets/brand/photocard.png',
                      }
                : item['preview'] ??
                      item['file'] ??
                      (item['backendAssetId'] == null
                          ? null
                          : {'__gmAsset': item['backendAssetId']});
            return Positioned(
              key: ValueKey((photo, i, item['id'])),
              left: (x * w).clamp(margin, right) - _controlInset,
              top: (y * h).clamp(margin, bottom) - _controlInset,
              width: width + _controlInset * 2,
              child: _ObjectControls(
                model: picked ? model : null,
                child: GestureDetector(
                  onTap: editing
                      ? () => model!.select(i, photo: photo)
                      : onItemTap == null
                      ? null
                      : () => onItemTap!(item, photo),
                  onPanStart: editing
                      ? (_) => model!.select(i, photo: photo)
                      : null,
                  onPanUpdate: editing
                      ? (event) {
                          final current = model!.selected;
                          if (current == null) return;
                          model!.patch({
                            'x':
                                ((current['x'] as num? ?? 15) +
                                        event.delta.dx * 100 / w)
                                    .clamp(0, (1 - width / w) * 100),
                            'y':
                                ((current['y'] as num? ?? 20) +
                                        event.delta.dy * 100 / h)
                                    .clamp(0, (1 - width / h) * 100),
                          });
                        }
                      : null,
                  child: Transform.rotate(
                    angle: angle,
                    child: photo
                        ? Polaroid(
                            item: item,
                            image: ref,
                            width: width,
                            picked: picked,
                          )
                        : Container(
                            padding: EdgeInsets.zero,
                            decoration: BoxDecoration(
                              color: photo ? Colors.white : Colors.transparent,
                              border: picked
                                  ? Border.all(
                                      color: const Color(0xff337668),
                                      width: 2,
                                    )
                                  : null,
                              boxShadow: photo
                                  ? const [
                                      BoxShadow(
                                        color: Color(0x44000000),
                                        blurRadius: 4,
                                        offset: Offset(2, 3),
                                      ),
                                    ]
                                  : null,
                            ),
                            child: Column(
                              mainAxisSize: MainAxisSize.min,
                              children: [
                                AspectRatio(
                                  aspectRatio: photo ? 1.27 : 1,
                                  child: Stack(
                                    fit: StackFit.expand,
                                    children: [
                                      if (!photo)
                                        Transform.translate(
                                          offset: Offset(
                                            3 - light.dx * 3,
                                            4 - light.dy * 3,
                                          ),
                                          child: ColorFiltered(
                                            colorFilter: const ColorFilter.mode(
                                              Color(0x500f1719),
                                              BlendMode.srcIn,
                                            ),
                                            child: NotebookImage(ref: ref),
                                          ),
                                        ),
                                      if (!photo && strength > 0)
                                        ShaderMask(
                                          blendMode: BlendMode.srcATop,
                                          shaderCallback: (rect) =>
                                              LinearGradient(
                                                begin: Alignment(
                                                  light.dx - 1.1,
                                                  light.dy - .65,
                                                ),
                                                end: Alignment(
                                                  light.dx + 1.1,
                                                  light.dy + .7,
                                                ),
                                                colors: [
                                                  Colors.transparent,
                                                  const Color(0xfffbe5ba).withValues(alpha: strength * .28),
                                                  Colors.white.withValues(alpha: strength),
                                                  const Color(0xfffbe5ba).withValues(alpha: strength * .24),
                                                  Colors.transparent,
                                                ],
                                                stops: const [.31, .45, .50, .53, .65],
                                              ).createShader(rect),
                                          child: NotebookImage(ref: ref),
                                        )
                                      else
                                        NotebookImage(ref: ref),
                                      if (photo && item['tape'] != 'none')
                                        Align(
                                          alignment: Alignment.topCenter,
                                          child: Transform.rotate(
                                            angle: -.15,
                                            child: Container(
                                              width: width * .40,
                                              height: 11,
                                              color: switch (item['tape']) {
                                                'mint' || 'mint-check' =>
                                                  const Color(0xbbadd4bc),
                                                'rose' || 'peach' =>
                                                  const Color(0xbbf2ac9b),
                                                'lavender' => const Color(
                                                  0xbbc6b0de,
                                                ),
                                                'sky-ticket' => const Color(
                                                  0xbb9ecbe0,
                                                ),
                                                _ => const Color(0xbbdfc28f),
                                              },
                                            ),
                                          ),
                                        ),
                                    ],
                                  ),
                                ),
                                if (photo &&
                                    item['caption'] is String &&
                                    item['caption'] != '')
                                  Padding(
                                    padding: const EdgeInsets.only(top: 4),
                                    child: Text(
                                      item['caption'],
                                      maxLines: 1,
                                      overflow: TextOverflow.ellipsis,
                                      style: const TextStyle(fontSize: 10),
                                    ),
                                  ),
                              ],
                            ),
                          ),
                  ),
                ),
              ),
            );
          }

          return Stack(
            fit: StackFit.expand,
            children: [
              if (legacyPhoto != null && photos.isEmpty)
                Align(
                  alignment: const Alignment(-.45, -.4),
                  child: SizedBox(
                    width: w * .45,
                    child: NotebookImage(ref: legacyPhoto),
                  ),
                ),
              for (var i = 0; i < photos.length; i++)
                if (photos[i]['removed'] != true) placement(photos[i], i, true),
              for (var i = 0; i < items.length; i++)
                placement(items[i], i, false),
              if (photos.isEmpty &&
                  items.isEmpty &&
                  legacyPhoto == null &&
                  showHint &&
                  !cabinet)
                const Center(child: Text('스티커와 사진을 모아 이 장을 꾸며 보세요.')),
            ],
          );
        },
      ),
    );
    return cabinet
        ? content
        : DiaryPageFrame(paper: background, child: content);
  }
}

/// Room around each placed object for the floating rotate/delete buttons.
/// The buttons sit inside the placement box so they stay tappable.
const double _controlInset = 16;

double _normalizedDegrees(double value) {
  final turned = ((value + 180) % 360 + 360) % 360 - 180;
  final snapped = (turned / 45).roundToDouble() * 45;
  return (turned - snapped).abs() <= 4 ? snapped : turned.roundToDouble();
}

/// Wraps a placed object. When [model] is set (the object is selected while
/// editing) a delete (×) button and a transform handle float beside the
/// object: dragging the handle rotates and resizes it together.
class _ObjectControls extends StatefulWidget {
  const _ObjectControls({required this.model, required this.child});
  final NotebookViewModel? model;
  final Widget child;

  @override
  State<_ObjectControls> createState() => _ObjectControlsState();
}

class _ObjectControlsState extends State<_ObjectControls> {
  Offset? _center;
  double _startPointer = 0, _startRotation = 0;
  double _startDistance = 1, _startSize = 25;

  Map<String, dynamic>? get _item => widget.model?.selected;

  void _start(DragStartDetails details) {
    final box = context.findRenderObject() as RenderBox?;
    final item = _item;
    if (box == null || !box.hasSize || item == null) return;
    _center = box.localToGlobal(box.size.center(Offset.zero));
    final delta = details.globalPosition - _center!;
    _startPointer = delta.direction;
    _startDistance = math.max(delta.distance, 8);
    _startRotation = (item['rotation'] as num? ?? 0).toDouble();
    _startSize = (item['size'] as num? ?? 25).toDouble();
  }

  /// One handle: the pointer's angle around the centre rotates the object and
  /// its distance from the centre scales it.
  void _transform(DragUpdateDetails details) {
    final center = _center;
    if (center == null) return;
    final delta = details.globalPosition - center;
    final turned =
        _startRotation + (delta.direction - _startPointer) * 180 / math.pi;
    final size = (_startSize * delta.distance / _startDistance).clamp(10, 90);
    widget.model?.patch({
      'rotation': _normalizedDegrees(turned),
      'size': (size * 10).roundToDouble() / 10,
    });
  }

  @override
  Widget build(BuildContext context) {
    final model = widget.model;
    final enabled = model != null && !model.busy;
    return Stack(
      clipBehavior: Clip.none,
      children: [
        Padding(
          padding: const EdgeInsets.all(_controlInset),
          child: widget.child,
        ),
        if (model != null) ...[
          Positioned(
            top: 0,
            right: 0,
            child: _ObjectButton(
              icon: Icons.close_rounded,
              tooltip: '떼기',
              filled: true,
              color: const Color(0xffd6453a),
              onTap: enabled ? model.remove : null,
            ),
          ),
          Positioned(
            bottom: 0,
            right: 0,
            child: MouseRegion(
              cursor: SystemMouseCursors.grab,
              child: GestureDetector(
                onPanStart: enabled ? _start : null,
                onPanUpdate: enabled ? _transform : null,
                onPanEnd: (_) => _center = null,
                child: const _ObjectButton(
                  icon: Icons.screen_rotation_alt_rounded,
                  tooltip: '끌어서 회전·크기 조절',
                  color: Color(0xff337668),
                ),
              ),
            ),
          ),
        ],
      ],
    );
  }
}

class _ObjectButton extends StatelessWidget {
  const _ObjectButton({
    required this.icon,
    required this.tooltip,
    required this.color,
    this.filled = false,
    this.onTap,
  });
  final IconData icon;
  final String tooltip;
  final Color color;
  final bool filled;
  final VoidCallback? onTap;

  @override
  Widget build(BuildContext context) => Tooltip(
    message: tooltip,
    child: Semantics(
      button: true,
      label: tooltip,
      child: GestureDetector(
        onTap: onTap,
        child: Container(
          width: 30,
          height: 30,
          decoration: BoxDecoration(
            color: filled ? color : Colors.white,
            shape: BoxShape.circle,
            border: Border.all(color: filled ? Colors.white : color, width: 2),
            boxShadow: const [
              BoxShadow(
                color: Color(0x44000000),
                blurRadius: 3,
                offset: Offset(0, 1),
              ),
            ],
          ),
          child: Icon(icon, size: 19, color: filled ? Colors.white : color),
        ),
      ),
    ),
  );
}

class _PaperLines extends CustomPainter {
  const _PaperLines(this.pattern);
  final String pattern;

  @override
  void paint(Canvas canvas, Size size) {
    final rule = Paint()..color = const Color(0x307e684b);
    if (pattern == 'lined' || pattern == 'grid') {
      for (double y = 30; y < size.height; y += 29) {
        canvas.drawLine(Offset(0, y), Offset(size.width, y), rule);
      }
    }
    if (pattern == 'grid') {
      for (double x = 29; x < size.width; x += 29) {
        canvas.drawLine(Offset(x, 0), Offset(x, size.height), rule);
      }
    }
    if (pattern == 'scrap') {
      _scrap(canvas, size);
      return;
    }
    if (pattern == 'dot') {
      for (double y = 24; y < size.height; y += 22) {
        for (double x = 24; x < size.width; x += 22) {
          canvas.drawCircle(Offset(x, y), 1, rule);
        }
      }
    }
  }

  /// Scrapbook paper: faint dot grid, paper grain and washi tape corners.
  void _scrap(Canvas canvas, Size size) {
    final dot = Paint()..color = const Color(0x267e684b);
    for (double y = 22; y < size.height; y += 20) {
      for (double x = 22; x < size.width; x += 20) {
        canvas.drawCircle(Offset(x, y), .9, dot);
      }
    }
    final grain = Paint()..color = const Color(0x0f5c4630);
    var seed = 7;
    for (var i = 0; i < (size.width * size.height / 900).clamp(0, 900); i++) {
      seed = (seed * 1103515245 + 12345) & 0x7fffffff;
      final x = (seed % 10000) / 10000 * size.width;
      seed = (seed * 1103515245 + 12345) & 0x7fffffff;
      final y = (seed % 10000) / 10000 * size.height;
      canvas.drawCircle(Offset(x, y), .7, grain);
    }
    void washi(Offset center, double angle, Color color) {
      canvas.save();
      canvas.translate(center.dx, center.dy);
      canvas.rotate(angle);
      final rect = Rect.fromCenter(center: Offset.zero, width: 92, height: 22);
      canvas.drawRect(rect, Paint()..color = color.withValues(alpha: .55));
      final stripe = Paint()
        ..color = Colors.white.withValues(alpha: .35)
        ..strokeWidth = 4;
      canvas.clipRect(rect);
      for (double x = -60; x < 60; x += 12) {
        canvas.drawLine(Offset(x, -14), Offset(x + 14, 14), stripe);
      }
      canvas.restore();
    }

    washi(const Offset(34, 14), -.65, const Color(0xfff2ac9b));
    washi(Offset(size.width - 30, 16), .7, const Color(0xff9ecbe0));
    washi(
      Offset(size.width - 34, size.height - 14),
      -.6,
      const Color(0xffadd4bc),
    );
  }

  @override
  bool shouldRepaint(_PaperLines oldDelegate) => oldDelegate.pattern != pattern;
}

/// Loads the handwriting face used for polaroid captions on first use. The
/// web build ships it under `reference/fonts/`; captions fall back to the
/// app font until (or if) it loads.
class Handwriting {
  static const family = 'NanumGgocNaeEum';
  static final ready = ValueNotifier(false);
  static Future<void>? _loading;

  static void ensure() => _loading ??= _load();

  static Future<void> _load() async {
    try {
      final response = await http
          .get(Uri.base.resolve('reference/fonts/NanumGgocNaeEum.ttf'))
          .timeout(const Duration(seconds: 30));
      if (response.statusCode != 200) return;
      final loader = FontLoader(family)
        ..addFont(Future.value(ByteData.sublistView(response.bodyBytes)));
      await loader.load();
      ready.value = true;
    } catch (_) {
      /* Captions keep the app font. */
    }
  }
}

/// A polaroid snapshot taped over a memo note: square photo cropped to
/// fill, a thick white bottom with the caption handwritten on it.
class Polaroid extends StatelessWidget {
  const Polaroid({
    super.key,
    required this.item,
    required this.image,
    required this.width,
    this.picked = false,
  });
  final Map<String, dynamic> item;
  final Object? image;
  final double width;
  final bool picked;

  static const _notes = {
    'mint': Color(0xffd9efe3),
    'mint-check': Color(0xffd9efe3),
    'rose': Color(0xfff6dbe0),
    'peach': Color(0xfff9e1d2),
    'lavender': Color(0xffe7def3),
    'sky-ticket': Color(0xffdbeaf6),
  };
  static const _tapes = {
    'mint': Color(0xbbadd4bc),
    'mint-check': Color(0xbbadd4bc),
    'rose': Color(0xbbf2ac9b),
    'peach': Color(0xbbf2ac9b),
    'lavender': Color(0xbbc6b0de),
    'sky-ticket': Color(0xbb9ecbe0),
  };

  @override
  Widget build(BuildContext context) {
    Handwriting.ensure();
    final tape = item['tape'] as String? ?? 'kraft';
    final caption = item['caption'] is String ? item['caption'] as String : '';
    final pad = width * .06;
    return Stack(
      clipBehavior: Clip.none,
      children: [
        // Memo note peeking out behind the snapshot.
        Positioned(
          left: -width * .1,
          top: width * .3,
          child: Transform.rotate(
            angle: -.08,
            child: Container(
              width: width * .9,
              height: width * 1.08,
              decoration: BoxDecoration(
                color: _notes[tape] ?? const Color(0xfff6e7a8),
                boxShadow: const [
                  BoxShadow(
                    color: Color(0x22000000),
                    blurRadius: 3,
                    offset: Offset(1, 2),
                  ),
                ],
              ),
              child: CustomPaint(painter: _MemoLines(width * .09)),
            ),
          ),
        ),
        Container(
          width: width,
          padding: EdgeInsets.fromLTRB(pad, pad, pad, 0),
          decoration: BoxDecoration(
            color: const Color(0xfffdfcf8),
            border: picked
                ? Border.all(color: const Color(0xff337668), width: 2)
                : null,
            boxShadow: const [
              BoxShadow(
                color: Color(0x44000000),
                blurRadius: 5,
                offset: Offset(2, 3),
              ),
            ],
          ),
          child: Column(
            mainAxisSize: MainAxisSize.min,
            children: [
              AspectRatio(
                aspectRatio: 1,
                child: ClipRect(
                  child: ColoredBox(
                    color: const Color(0xffe9e4da),
                    child: SizedBox.expand(
                      child: NotebookImage(ref: image, fit: BoxFit.cover),
                    ),
                  ),
                ),
              ),
              SizedBox(
                height: width * .24,
                child: Center(
                  child: ValueListenableBuilder(
                    valueListenable: Handwriting.ready,
                    builder: (_, ready, _) => Text(
                      caption,
                      maxLines: 1,
                      overflow: TextOverflow.ellipsis,
                      style: TextStyle(
                        fontFamily: ready ? Handwriting.family : null,
                        fontSize: width * (ready ? .1 : .075),
                        color: const Color(0xff3b3a46),
                      ),
                    ),
                  ),
                ),
              ),
            ],
          ),
        ),
        if (tape != 'none')
          Positioned(
            top: -width * .05,
            left: width * .3,
            child: Transform.rotate(
              angle: -.15,
              child: Container(
                width: width * .4,
                height: width * .1,
                color: _tapes[tape] ?? const Color(0xbbdfc28f),
              ),
            ),
          ),
      ],
    );
  }
}

class _MemoLines extends CustomPainter {
  const _MemoLines(this.gap);
  final double gap;

  @override
  void paint(Canvas canvas, Size size) {
    final rule = Paint()
      ..color = const Color(0x307e684b)
      ..strokeWidth = .8;
    for (double y = gap * 1.6; y < size.height - 4; y += gap) {
      canvas.drawLine(Offset(6, y), Offset(size.width - 6, y), rule);
    }
  }

  @override
  bool shouldRepaint(_MemoLines oldDelegate) => oldDelegate.gap != gap;
}
