import 'dart:math' as math;
import 'dart:typed_data';

import 'package:material_ui/material_ui.dart';
import 'package:http/http.dart' as http;

import '../api.dart';
import 'notebook_model.dart';
import 'notebook_repository.dart';
import 'notebook_view_model.dart';
import 'studio_art.dart';

class NotebookImage extends StatefulWidget {
  const NotebookImage({super.key, required this.ref});
  final Object? ref;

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
    final response = await http
        .get(Api.uri(path), headers: Api.headers)
        .timeout(const Duration(seconds: 15));
    if (response.statusCode != 200) throw Exception('공개 사진을 불러오지 못했어요.');
    return response.bodyBytes;
  }

  @override
  Widget build(BuildContext context) {
    if (widget.ref is String && (widget.ref as String).startsWith('assets/')) {
      return Image.asset(widget.ref as String, fit: BoxFit.contain);
    }
    return FutureBuilder<Uint8List>(
      future: _bytes,
      builder: (context, snapshot) => snapshot.hasData
          ? Image.memory(
              snapshot.data!,
              fit: BoxFit.contain,
              gaplessPlayback: true,
            )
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
          : _PaperLines(paper['pattern'] as String? ?? 'lined'),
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
                  math.min(w * size, h * (photo ? .7 : .62)),
                  (math.min(w, h) - 12) / reach,
                )
                .clamp(1.0, double.infinity);
            final margin = (reach - 1) * width / 2 + 5;
            final right = math.max(margin, w - width - margin);
            final bottom = math.max(margin, h - width - margin);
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
                    child: Container(
                      padding: EdgeInsets.all(photo ? 6 : 0),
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
                                    shaderCallback: (rect) => LinearGradient(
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
                                        const Color(
                                          0xffffedb9,
                                        ).withValues(alpha: strength),
                                        Colors.transparent,
                                      ],
                                      stops: const [.36, .50, .64],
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
                                          'mint' || 'mint-check' => const Color(
                                            0xbbadd4bc,
                                          ),
                                          'rose' ||
                                          'peach' => const Color(0xbbf2ac9b),
                                          'lavender' => const Color(0xbbc6b0de),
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
    if (pattern == 'dot') {
      for (double y = 24; y < size.height; y += 22) {
        for (double x = 24; x < size.width; x += 22) {
          canvas.drawCircle(Offset(x, y), 1, rule);
        }
      }
    }
  }

  @override
  bool shouldRepaint(_PaperLines oldDelegate) => oldDelegate.pattern != pattern;
}
