import 'package:material_ui/material_ui.dart';

/// Interactive lighting preview for the sticker's transparent thumbnail.
class StickerPreview extends StatefulWidget {
  const StickerPreview({super.key, required this.child});

  final Widget child;

  @override
  State<StickerPreview> createState() => _StickerPreviewState();
}

class _StickerPreviewState extends State<StickerPreview> {
  Offset _tilt = Offset.zero;

  @override
  Widget build(BuildContext context) => LayoutBuilder(
    builder: (context, size) {
      void move(Offset point) => setState(() {
        _tilt = Offset(
          (point.dx / size.maxWidth * 2 - 1).clamp(-1, 1).toDouble(),
          (point.dy / size.maxHeight * 2 - 1).clamp(-1, 1).toDouble(),
        );
      });

      void reset() => setState(() => _tilt = Offset.zero);

      return Semantics(
        hint: '스티커 위에서 마우스를 움직이거나 드래그하면 표면이 빛나요.',
        child: MouseRegion(
          onHover: (event) => move(event.localPosition),
          onExit: (_) => reset(),
          cursor: SystemMouseCursors.grab,
          child: GestureDetector(
            behavior: HitTestBehavior.opaque,
            onPanUpdate: (event) => move(event.localPosition),
            onPanEnd: (_) => reset(),
            onPanCancel: reset,
            child: Transform(
              alignment: Alignment.center,
              transform: Matrix4.identity()
                ..setEntry(3, 2, .001)
                ..rotateX(-_tilt.dy * .34)
                ..rotateY(_tilt.dx * .42),
              child: ShaderMask(
                blendMode: BlendMode.srcATop,
                shaderCallback: (rect) => LinearGradient(
                  begin: Alignment(_tilt.dx - 1, _tilt.dy - .7),
                  end: Alignment(_tilt.dx + 1, _tilt.dy + .7),
                  colors: [
                    Colors.transparent,
                    const Color(
                      0xffffe7b1,
                    ).withValues(alpha: .46 * _tilt.distance.clamp(0, 1)),
                    Colors.transparent,
                  ],
                  stops: const [.36, .50, .64],
                ).createShader(rect),
                child: widget.child,
              ),
            ),
          ),
        ),
      );
    },
  );
}
