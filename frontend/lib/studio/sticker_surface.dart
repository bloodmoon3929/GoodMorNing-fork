import 'dart:ui' as ui;

import 'package:flutter/services.dart';
import 'package:http/http.dart' as http;
import 'package:material_ui/material_ui.dart';

import '../api.dart';
import 'book_board.dart';
import 'notebook_repository.dart';

class GlossySticker extends StatefulWidget {
  const GlossySticker({
    super.key,
    required this.image,
    this.light = Offset.zero,
    this.strength = 0,
  });

  final Object? image;
  final Offset light;
  final double strength;

  @override
  State<GlossySticker> createState() => _GlossyStickerState();
}

typedef _Surface = ({
  ui.FragmentShader shader,
  ui.Image albedo,
  ui.Image? normals,
});

class _GlossyStickerState extends State<GlossySticker> {
  static final _program = ui.FragmentProgram.fromAsset(
    'shaders/sticker_surface.frag',
  );
  late Future<_Surface?> _surface = _load(widget.image);

  @override
  void didUpdateWidget(GlossySticker oldWidget) {
    super.didUpdateWidget(oldWidget);
    if (oldWidget.image.toString() != widget.image.toString()) {
      final old = _surface;
      _surface = _load(widget.image);
      _release(old);
    }
  }

  @override
  void dispose() {
    _release(_surface);
    super.dispose();
  }

  void _release(Future<_Surface?> pending) {
    pending.then((surface) {
      surface?.shader.dispose();
      surface?.albedo.dispose();
      surface?.normals?.dispose();
    });
  }

  Future<ui.Image> _decode(Uint8List bytes) async {
    final codec = await ui.instantiateImageCodec(bytes);
    try {
      return (await codec.getNextFrame()).image;
    } finally {
      codec.dispose();
    }
  }

  Future<Uint8List?> _stickerBytes(Object? ref) async {
    if (ref is String && ref.startsWith('assets/')) {
      final bytes = await rootBundle.load(ref);
      return bytes.buffer.asUint8List(bytes.offsetInBytes, bytes.lengthInBytes);
    }
    final publicImage = ref is Map ? ref['public_image'] : null;
    if (publicImage is String &&
        publicImage.startsWith('/api/collectors/diaries/')) {
      if (Api.demo) return Api.image(publicImage);
      final response = await http.get(
        Api.uri(publicImage),
        headers: Api.headers,
      );
      return response.statusCode == 200 ? response.bodyBytes : null;
    }
    final path = NotebookRepository.thumbnailPath(ref);
    return path == null ? null : Api.image(path);
  }

  Future<ui.Image?> _normalMap(Object? ref) async {
    final id = ref is Map ? ref['__gmAsset'] : null;
    if (Api.demo || id is! String) return null;
    try {
      final path = '/files/${Uri.encodeComponent(id)}/normal.png';
      return await _decode(await Api.image(path));
    } catch (_) {
      return null;
    }
  }

  Future<_Surface?> _load(Object? ref) async {
    try {
      final program = await _program;
      final bytes = await _stickerBytes(ref);
      if (bytes == null) return null;
      final albedo = await _decode(bytes);
      final normals = await _normalMap(ref);
      return (
        shader: program.fragmentShader(),
        albedo: albedo,
        normals: normals,
      );
    } catch (_) {
      return null;
    }
  }

  @override
  Widget build(BuildContext context) => FutureBuilder<_Surface?>(
    future: _surface,
    builder: (context, snapshot) {
      final surface = snapshot.connectionState == ConnectionState.done
          ? snapshot.data
          : null;
      if (surface == null) return NotebookImage(ref: widget.image);
      return CustomPaint(
        painter: _SurfacePainter(surface, widget.light, widget.strength),
        size: Size.infinite,
      );
    },
  );
}

class _SurfacePainter extends CustomPainter {
  const _SurfacePainter(this.surface, this.light, this.strength);
  final _Surface surface;
  final Offset light;
  final double strength;

  @override
  void paint(Canvas canvas, Size size) {
    final imageSize = Size(
      surface.albedo.width.toDouble(),
      surface.albedo.height.toDouble(),
    );
    final fit = applyBoxFit(BoxFit.contain, imageSize, size);
    final rect = Alignment.center.inscribe(fit.destination, Offset.zero & size);
    if (rect.isEmpty) return;
    final shader = surface.shader
      ..setFloat(0, rect.width)
      ..setFloat(1, rect.height)
      ..setFloat(2, light.dx)
      ..setFloat(3, light.dy)
      ..setFloat(4, strength.clamp(0, 1).toDouble())
      ..setFloat(5, surface.normals == null ? 0 : 1)
      ..setImageSampler(0, surface.albedo)
      ..setImageSampler(1, surface.normals ?? surface.albedo);
    canvas.save();
    canvas.translate(rect.left, rect.top);
    canvas.drawRect(Offset.zero & rect.size, Paint()..shader = shader);
    canvas.restore();
  }

  @override
  bool shouldRepaint(_SurfacePainter old) =>
      old.surface != surface || old.light != light || old.strength != strength;
}
