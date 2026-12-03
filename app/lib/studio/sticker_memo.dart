import 'dart:math' as math;

import 'package:material_ui/material_ui.dart';
import 'package:web/web.dart' as web;

import 'book_board.dart';

/// Shows a sticky memo next to a long-pressed sticker with its name, the
/// linked goods and the link (or a note that there is none). Tapping
/// anywhere else peels it off again.
Future<void> showStickerMemo(
  BuildContext context,
  Map<String, dynamic> item,
  Offset at,
) {
  final goods = item['goods'] is Map ? item['goods'] as Map : const {};
  final raw = item['url'] ?? goods['url'];
  final uri = raw is String ? Uri.tryParse(raw) : null;
  final link = uri != null && (uri.scheme == 'https' || uri.scheme == 'http')
      ? uri
      : null;
  final name = (item['name'] ?? goods['title'] ?? '스티커').toString();
  final title = goods['title'] is String && goods['title'] != name
      ? goods['title'] as String
      : item['goods_title'] is String
      ? item['goods_title'] as String
      : null;
  final source = goods['source'] is String ? goods['source'] as String : null;
  return showGeneralDialog<void>(
    context: context,
    barrierDismissible: true,
    barrierLabel: '메모 닫기',
    barrierColor: Colors.transparent,
    transitionDuration: MediaQuery.disableAnimationsOf(context)
        ? Duration.zero
        : const Duration(milliseconds: 180),
    pageBuilder: (dialog, _, _) => LayoutBuilder(
      builder: (dialog, screen) {
        const width = 230.0, height = 190.0, gap = 18.0;
        final right = at.dx + gap + width <= screen.maxWidth - 8;
        final left = right ? at.dx + gap : at.dx - gap - width;
        final double top = (at.dy - height / 2).clamp(
          8.0,
          math.max(8.0, screen.maxHeight - height - 8),
        );
        return Stack(
          children: [
            Positioned(
              left: left.toDouble().clamp(
                8.0,
                math.max(8.0, screen.maxWidth - width - 8),
              ),
              top: top,
              width: width,
              child: _Memo(
                name: name,
                title: title,
                source: source,
                link: link,
                tilt: right ? .035 : -.035,
              ),
            ),
          ],
        );
      },
    ),
    transitionBuilder: (_, animation, _, child) => FadeTransition(
      opacity: animation,
      child: ScaleTransition(
        scale: Tween(begin: .92, end: 1.0).animate(
          CurvedAnimation(parent: animation, curve: Curves.easeOutBack),
        ),
        child: child,
      ),
    ),
  );
}

class _Memo extends StatelessWidget {
  const _Memo({
    required this.name,
    required this.title,
    required this.source,
    required this.link,
    required this.tilt,
  });
  final String name;
  final String? title, source;
  final Uri? link;
  final double tilt;

  @override
  Widget build(BuildContext context) {
    Handwriting.ensure();
    return Transform.rotate(
      angle: tilt,
      child: Material(
        type: MaterialType.transparency,
        child: Stack(
          clipBehavior: Clip.none,
          children: [
            Container(
              padding: const EdgeInsets.fromLTRB(16, 20, 14, 10),
              decoration: const BoxDecoration(
                color: Color(0xfffff4b8),
                boxShadow: [
                  BoxShadow(
                    color: Color(0x33000000),
                    blurRadius: 8,
                    offset: Offset(2, 4),
                  ),
                ],
              ),
              child: ValueListenableBuilder(
                valueListenable: Handwriting.ready,
                builder: (context, ready, _) {
                  final hand = TextStyle(
                    fontFamily: ready ? Handwriting.family : null,
                    color: const Color(0xff3b3a46),
                  );
                  return Column(
                    crossAxisAlignment: CrossAxisAlignment.start,
                    mainAxisSize: MainAxisSize.min,
                    children: [
                      Text(
                        name,
                        maxLines: 2,
                        overflow: TextOverflow.ellipsis,
                        style: hand.copyWith(
                          fontSize: ready ? 22 : 16,
                          fontWeight: ready ? null : FontWeight.w700,
                        ),
                      ),
                      if (title != null) ...[
                        const SizedBox(height: 4),
                        Text(
                          title!,
                          maxLines: 2,
                          overflow: TextOverflow.ellipsis,
                          style: hand.copyWith(fontSize: ready ? 17 : 13),
                        ),
                      ],
                      if (source != null)
                        Text(
                          source!,
                          style: const TextStyle(
                            fontSize: 11,
                            color: Color(0xff7a6c45),
                          ),
                        ),
                      const SizedBox(height: 8),
                      if (link == null)
                        Text(
                          '연결된 링크가 아직 없어요.',
                          style: hand.copyWith(
                            fontSize: ready ? 17 : 13,
                            color: const Color(0xff8a6d3b),
                          ),
                        )
                      else ...[
                        Text(
                          link!.host,
                          maxLines: 1,
                          overflow: TextOverflow.ellipsis,
                          style: const TextStyle(
                            fontSize: 11,
                            color: Color(0xff6d7684),
                          ),
                        ),
                        Align(
                          alignment: Alignment.centerRight,
                          child: TextButton.icon(
                            onPressed: () {
                              web.window.open(
                                link.toString(),
                                '_blank',
                                'noopener,noreferrer',
                              );
                              Navigator.pop(context);
                            },
                            icon: const Icon(Icons.open_in_new, size: 16),
                            label: const Text('링크 열기'),
                          ),
                        ),
                      ],
                    ],
                  );
                },
              ),
            ),
            // Tape holding the memo to the page.
            Positioned(
              top: -8,
              left: 70,
              child: Transform.rotate(
                angle: -.12,
                child: Container(
                  width: 74,
                  height: 18,
                  color: const Color(0xbbdfc28f),
                ),
              ),
            ),
          ],
        ),
      ),
    );
  }
}
