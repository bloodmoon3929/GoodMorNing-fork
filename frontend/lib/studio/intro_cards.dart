import 'package:flutter/services.dart';
import 'package:material_ui/material_ui.dart';
import 'package:web/web.dart' as web;

/// First-visit intro: swipe through the pictures in `frontend/intro/`
/// (shown in file-name order, e.g. 01.png, 02.png). Dots at the bottom show
/// how many there are, the current one in green; "건너뛰기" skips and the last
/// card shows "완료". Shown once per browser; with no pictures it never shows.
class IntroCards extends StatefulWidget {
  const IntroCards({super.key, required this.images});
  final List<String> images;

  static const _seenKey = 'gm-intro-seen-v1';
  static const _folder = 'intro/';
  static const _extensions = ['.png', '.jpg', '.jpeg', '.webp', '.gif'];
  static const green = Color(0xff2f9e5b);

  /// The intro pictures bundled from `frontend/intro/`, in name order.
  static Future<List<String>> bundledImages() async {
    try {
      final manifest = await AssetManifest.loadFromAssetBundle(rootBundle);
      return manifest
          .listAssets()
          .where(
            (path) =>
                path.startsWith(_folder) &&
                _extensions.any(path.toLowerCase().endsWith),
          )
          .toList()
        ..sort();
    } catch (_) {
      return const [];
    }
  }

  static bool get _seen {
    try {
      return web.window.localStorage.getItem(_seenKey) == '1';
    } catch (_) {
      return false;
    }
  }

  static void _markSeen() {
    try {
      web.window.localStorage.setItem(_seenKey, '1');
    } catch (_) {
      /* Private browsing: the intro may show again next visit. */
    }
  }

  /// Shows the intro on the first visit, if there are pictures for it.
  static Future<void> maybeShow(BuildContext context) async {
    if (_seen) return;
    final pictures = await bundledImages();
    if (pictures.isEmpty || !context.mounted) return;
    await Navigator.of(context).push(
      PageRouteBuilder<void>(
        opaque: false,
        barrierColor: Colors.black54,
        settings: const RouteSettings(name: 'intro'),
        pageBuilder: (_, _, _) => IntroCards(images: pictures),
      ),
    );
    _markSeen();
  }

  @override
  State<IntroCards> createState() => _IntroCardsState();
}

class _IntroCardsState extends State<IntroCards> {
  final _pages = PageController();
  int index = 0;

  @override
  void dispose() {
    _pages.dispose();
    super.dispose();
  }

  void _close() => Navigator.of(context).pop();

  @override
  Widget build(BuildContext context) {
    final count = widget.images.length;
    final last = index == count - 1;
    return Scaffold(
      backgroundColor: Colors.white,
      body: SafeArea(
        child: Column(
          children: [
            Expanded(
              child: PageView.builder(
                controller: _pages,
                itemCount: count,
                onPageChanged: (value) => setState(() => index = value),
                itemBuilder: (_, i) => Padding(
                  padding: const EdgeInsets.fromLTRB(20, 20, 20, 8),
                  child: Image.asset(
                    widget.images[i],
                    fit: BoxFit.contain,
                    semanticLabel: '소개 ${i + 1} / $count',
                  ),
                ),
              ),
            ),
            Semantics(
              label: '소개 $count장 중 ${index + 1}번째',
              child: Row(
                mainAxisAlignment: MainAxisAlignment.center,
                children: [
                  for (var i = 0; i < count; i++)
                    AnimatedContainer(
                      duration: const Duration(milliseconds: 200),
                      margin: const EdgeInsets.symmetric(horizontal: 4),
                      width: i == index ? 10 : 8,
                      height: i == index ? 10 : 8,
                      decoration: BoxDecoration(
                        shape: BoxShape.circle,
                        color: i == index
                            ? IntroCards.green
                            : const Color(0xffcfd6dd),
                      ),
                    ),
                ],
              ),
            ),
            const SizedBox(height: 6),
            Text(
              '${index + 1} / $count',
              style: const TextStyle(fontSize: 12, color: Color(0xff6d7684)),
            ),
            Padding(
              padding: const EdgeInsets.fromLTRB(16, 8, 16, 14),
              child: Row(
                children: [
                  if (!last)
                    TextButton(
                      onPressed: _close,
                      child: const Text('가이드 건너뛰기'),
                    ),
                  const Spacer(),
                  if (last)
                    FilledButton(
                      onPressed: _close,
                      style: FilledButton.styleFrom(
                        backgroundColor: IntroCards.green,
                      ),
                      child: const Text('완료'),
                    )
                  else
                    FilledButton.tonal(
                      onPressed: () => _pages.nextPage(
                        duration: const Duration(milliseconds: 280),
                        curve: Curves.easeOut,
                      ),
                      child: const Text('다음'),
                    ),
                ],
              ),
            ),
          ],
        ),
      ),
    );
  }
}
