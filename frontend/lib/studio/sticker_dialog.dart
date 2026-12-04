import 'dart:convert';
import 'dart:math' as math;
import 'dart:ui' as ui;

import 'package:file_picker/file_picker.dart';
import 'package:flutter/services.dart';
import 'package:material_ui/material_ui.dart';

import '../api.dart';
import '../demo/demo_album.dart';
import '../photo_format.dart';
import '../photo_selection.dart';

class StickerDialog extends StatefulWidget {
  const StickerDialog({super.key});

  @override
  State<StickerDialog> createState() => _StickerDialogState();
}

class _StickerDialogState extends State<StickerDialog> {
  final name = TextEditingController();
  Uint8List? photo, preview;
  String filename = '';
  String? barcode, error;
  bool wholeImage = true, busy = false;
  Rect? box;
  double ratio = 1;

  @override
  void dispose() {
    name.dispose();
    super.dispose();
  }

  Future<void> select(Future<void> Function() pick) async {
    if (busy) return;
    setState(() => busy = true);
    try {
      await pick();
    } catch (failure) {
      if (mounted) {
        setState(
          () => error = failure is FormatException
              ? failure.message
              : Api.errorMessage(failure),
        );
      }
    } finally {
      if (mounted) setState(() => busy = false);
    }
  }

  Future<void> openPhoto(
    Uint8List bytes,
    String file, {
    String? sampleCode,
  }) async {
    if (bytes.length > 16 * 1024 * 1024) {
      throw const FormatException('16MB 이하의 사진을 골라 주세요.');
    }
    if (isGif(bytes)) {
      throw const FormatException(
        'GIF는 폴라로이드에서 사용할 수 있어요. 스티커에는 정지 사진을 골라 주세요.',
      );
    }
    final ui.Codec codec;
    try {
      codec = await ui.instantiateImageCodec(bytes);
    } catch (_) {
      throw const FormatException(
        '이 사진 형식을 열 수 없어요. JPEG, PNG, WebP 같은 정지 사진을 골라 주세요.',
      );
    }
    try {
      if (codec.frameCount != 1) {
        throw const FormatException('움직이지 않는 사진을 골라 주세요.');
      }
      final frame = await codec.getNextFrame();
      try {
        if (frame.image.width * frame.image.height > 24000000 ||
            frame.image.width < 32 ||
            frame.image.height < 32) {
          throw Exception('가로·세로 32px 이상, 2,400만 화소 이하의 사진을 골라 주세요.');
        }
        final png = isPng(bytes) ? bytes : await _encodePng(frame.image);
        if (png == null || png.length > 16 * 1024 * 1024) {
          throw const FormatException('변환한 사진이 16MB를 넘어요. 해상도가 작은 사진을 골라 주세요.');
        }
        if (!mounted) return;
        final stem = file.replaceFirst(RegExp(r'\.[^.]+$'), '');
        setState(() {
          photo = png;
          preview = null;
          filename = '$stem.png';
          barcode = sampleCode;
          name.text = stem;
          box = null;
          wholeImage = true;
          ratio = frame.image.width / frame.image.height;
          error = null;
        });
      } finally {
        frame.image.dispose();
      }
    } finally {
      codec.dispose();
    }
  }

  Future<Uint8List?> _encodePng(ui.Image image) async {
    final scale = math.min(1.0, 1600 / math.max(image.width, image.height));
    final width = math.max(32, (image.width * scale).round());
    final height = math.max(32, (image.height * scale).round());
    if (scale == 1 || width == 32 || height == 32) {
      return (await image.toByteData(
        format: ui.ImageByteFormat.png,
      ))?.buffer.asUint8List();
    }
    final recorder = ui.PictureRecorder();
    ui.Canvas(recorder).drawImageRect(
      image,
      ui.Rect.fromLTWH(0, 0, image.width.toDouble(), image.height.toDouble()),
      ui.Rect.fromLTWH(0, 0, width.toDouble(), height.toDouble()),
      ui.Paint()..filterQuality = ui.FilterQuality.medium,
    );
    final picture = recorder.endRecording();
    try {
      final resized = await picture.toImage(width, height);
      try {
        return (await resized.toByteData(
          format: ui.ImageByteFormat.png,
        ))?.buffer.asUint8List();
      } finally {
        resized.dispose();
      }
    } finally {
      picture.dispose();
    }
  }

  Future<void> pick() => select(() async {
    final chosen = await FilePicker.platform.pickFiles(
      type: FileType.image,
      withData: true,
    );
    final file = chosen?.files.single;
    final bytes = file?.bytes;
    if (file != null && bytes != null && mounted) {
      await openPhoto(bytes, file.name);
    }
  });

  Future<void> pickSample(Map<String, String> sample) => select(() async {
    final data = await rootBundle.load(sample['photo']!);
    await openPhoto(
      data.buffer.asUint8List(data.offsetInBytes, data.lengthInBytes),
      sample['title']!,
      sampleCode: sample['code'],
    );
  });

  Map<String, String> get fields {
    final area = wholeImage ? const Rect.fromLTRB(0, 0, 1, 1) : box!;
    return {
      'name': name.text.trim(),
      'engine': 'sam2-gaussian',
      'background': 'auto',
      'box': jsonEncode([area.left, area.top, area.right, area.bottom]),
    };
  }

  Future<void> showPreview() async {
    if (busy || photo == null) return;
    if (!wholeImage && (box == null || box!.width < .02 || box!.height < .02)) {
      setState(() => error = '굿즈를 감싸는 영역을 조금 더 크게 그려 주세요.');
      return;
    }
    await select(() async {
      setState(() => error = null);
      final response = await Api.upload(
        '/api/stickers/preview',
        photo!,
        filename,
        fields,
      );
      if (!mounted) return;
      setState(() => preview = base64Decode(response['preview_png'] as String));
    });
  }

  void finish() {
    if (name.text.trim().isEmpty) {
      setState(() => error = '스티커 이름을 입력해 주세요.');
      return;
    }
    Navigator.of(context, rootNavigator: true).pop({
      'name': name.text.trim(),
      'photo': photo,
      'filename': filename,
      'fields': fields,
      if (barcode != null) 'demo_barcode': barcode,
    });
  }

  @override
  Widget build(BuildContext context) => AlertDialog(
    backgroundColor: const Color(0xfffffaf2),
    scrollable: true,
    title: Text(preview == null ? '사진으로 스티커 만들기' : '이 모양으로 만들까요?'),
    content: SizedBox(
      width: 470,
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.stretch,
        mainAxisSize: MainAxisSize.min,
        children: [
          if (preview case final Uint8List image) ...[
            Container(
              height: 240,
              padding: const EdgeInsets.all(16),
              decoration: BoxDecoration(
                color: const Color(0xffe7eee6),
                borderRadius: BorderRadius.circular(18),
              ),
              child: Image.memory(
                image,
                fit: BoxFit.contain,
                semanticLabel: '굿즈 미리보기',
              ),
            ),
            const SizedBox(height: 12),
            Text(Api.demo ? '고른 영역과 투명 배경을 확인해요.' : '굿즈만 잘 분리됐는지 확인해 주세요.'),
            const SizedBox(height: 12),
            TextField(
              controller: name,
              maxLength: 60,
              decoration: const InputDecoration(labelText: '스티커 이름'),
            ),
          ] else ...[
            if (photo == null)
              const Padding(
                padding: EdgeInsets.only(bottom: 12),
                child: Text('JPEG·PNG·WebP 등 정지 사진을 골라 굿즈의 분리 결과를 확인해요.'),
              ),
            if (photo != null) ...[
              PhotoSelection(
                key: ValueKey(photo),
                bytes: photo!,
                ratio: ratio,
                selection: wholeImage ? null : box,
                enabled: !busy && !wholeImage,
                onChanged: (area) {
                  setState(() {
                    box = area;
                    error = null;
                  });
                  if (area.width >= .02 && area.height >= .02) showPreview();
                },
              ),
              CheckboxListTile(
                value: wholeImage,
                onChanged: busy
                    ? null
                    : (value) => setState(() {
                        wholeImage = value ?? true;
                        error = null;
                      }),
                title: const Text('사진 전체 사용'),
                subtitle: wholeImage
                    ? null
                    : const Text('굿즈를 감싸는 영역을 사진 위에 그려 주세요.'),
                contentPadding: EdgeInsets.zero,
              ),
            ],
            if (photo == null || !busy)
              OutlinedButton.icon(
                onPressed: busy ? null : pick,
                icon: const Icon(Icons.add_photo_alternate_outlined),
                label: const Text('내 사진첩에서 선택'),
              ),
            if (photo == null) ...[
              const SizedBox(height: 14),
              const Text('더미 사진첩'),
              const SizedBox(height: 8),
              Wrap(
                spacing: 8,
                runSpacing: 8,
                children: [
                  for (final sample in demoAlbum)
                    OutlinedButton.icon(
                      onPressed: busy ? null : () => pickSample(sample),
                      icon: Image.asset(
                        sample['photo']!,
                        width: 37,
                        height: 37,
                        fit: BoxFit.contain,
                      ),
                      label: Text(sample['title']!),
                    ),
                ],
              ),
            ],
          ],
          if (busy)
            const Padding(
              padding: EdgeInsets.only(top: 12),
              child: LinearProgressIndicator(),
            ),
          if (error case final String message) ...[
            const SizedBox(height: 10),
            Text(
              message,
              style: TextStyle(color: Theme.of(context).colorScheme.error),
            ),
          ],
        ],
      ),
    ),
    actions: [
      if (preview == null)
        TextButton(
          onPressed: () => Navigator.of(context, rootNavigator: true).pop(),
          child: const Text('취소'),
        )
      else
        TextButton(
          onPressed: () => setState(() {
            preview = null;
            wholeImage = false;
            error = null;
          }),
          child: const Text('영역 다시 선택'),
        ),
      FilledButton(
        onPressed: busy || photo == null
            ? null
            : preview == null
            ? showPreview
            : finish,
        child: Text(preview == null ? '미리보기' : '다음 · 굿즈 연결'),
      ),
    ],
  );
}
