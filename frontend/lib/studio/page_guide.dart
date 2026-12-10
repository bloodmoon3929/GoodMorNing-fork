import 'dart:async';
import 'dart:convert';

import 'package:material_ui/material_ui.dart';
import 'package:web/web.dart' as web;

/// First-visit help, one screen at a time: the first time a screen opens it
/// points at what to press there (orange outline, like the FigCraft
/// prototype's "누를 수 있는 곳") and says what it does. Screens seen once are
/// remembered in the browser; the "?" button replays the current screen.
class GuideStep {
  const GuideStep(this.targets, this.title, this.body);

  /// GuideTarget ids to point at; the first one on screen is used. Empty
  /// shows the card in the middle without an outline.
  final List<String> targets;
  final String title, body;
}

const _guides = <String, List<GuideStep>>{
  'home': [
    GuideStep(['home.safe'], '내 금고', '다이얼을 눌러 금고를 열고, 안에 있는 다이어리를 눌러 꺼내요.'),
    GuideStep(
      ['home.decorate'],
      '금고 꾸미기',
      '내 보물함의 스티커와 폴라로이드를 금고 문에 붙일 수 있어요.',
    ),
  ],
  'treasure': [
    GuideStep(
      ['treasure.tabs'],
      '스티커 · 폴라로이드',
      '모은 보물을 종류별로 나눠 보고, 최신순이나 카테고리로 정리해요.',
    ),
    GuideStep(
      ['treasure.create'],
      '보물 추가',
      '굿즈 사진으로 볼록 스티커를 만들거나, 사진을 폴라로이드로 올려요.',
    ),
  ],
  'diary': [
    GuideStep(['diary.shelf'], '내 다이어리', '좌우로 밀어 책을 고르고, 가운데 표지를 눌러 펼쳐요.'),
  ],
  'diary.open': [
    GuideStep(
      ['diary.book'],
      '장 넘기기',
      '책을 좌우로 밀거나 모서리를 끌어 장을 넘겨요. 마지막 장을 넘기면 책 뒷면이 나와요.',
    ),
    GuideStep(
      ['diary.drawer', 'layout.footer'],
      '스티커 붙이기',
      '보물함에서 스티커를 누르면 지금 장에 붙어요. 원하는 자리에 놓으려면 끌어다 놓아요(휴대폰은 길게 눌러 끌기).',
    ),
    GuideStep(
      ['diary.focus'],
      '다이어리만 보기',
      '꾸민 장을 크게 볼 때 눌러요. 붙인 스티커는 끌어서 옮기고, 옆 버튼으로 돌리거나 떼요.',
    ),
  ],
  'browse': [
    GuideStep(
      ['browse.publish'],
      '훔쳐보기',
      '다른 수집가가 공개한 다이어리를 구경해요. 내 다이어리도 여기서 공개할 수 있어요.',
    ),
  ],
  'nearby': [
    GuideStep(
      ['nearby.share'],
      '근처 수집가',
      '공유 시간을 고르고 켜면, 가까이 있는 수집가의 거리와 방향이 보여요.',
    ),
  ],
};

class PageGuide {
  PageGuide._();
  static final instance = PageGuide._();

  static const _seenKey = 'gm-guide-seen-v1';
  static const orange = Color(0xffff7a2f);

  final _targets = <String, GlobalKey>{};
  OverlayEntry? _entry;

  bool hasGuide(String page) => _guides.containsKey(page);

  Set<String> get _seen {
    try {
      final raw = web.window.localStorage.getItem(_seenKey);
      return raw == null ? {} : Set<String>.from(jsonDecode(raw) as List);
    } catch (_) {
      return {};
    }
  }

  void _markSeen(String page) {
    try {
      web.window.localStorage.setItem(
        _seenKey,
        jsonEncode({..._seen, page}.toList()),
      );
    } catch (_) {
      /* Private browsing: the guide may show again next visit. */
    }
  }

  /// Shows [page]'s guide if this browser has not seen it yet.
  void maybeShow(BuildContext context, String page) {
    if (!hasGuide(page) || _seen.contains(page)) return;
    show(context, page);
  }

  /// Shows [page]'s guide now (the "?" button).
  void show(BuildContext context, String page) {
    final steps = _guides[page];
    if (steps == null || _entry != null) return;
    final overlay = Overlay.maybeOf(context, rootOverlay: true);
    if (overlay == null) return;
    late final OverlayEntry entry;
    entry = OverlayEntry(
      builder: (_) => _GuideOverlay(
        steps: steps,
        locate: _locate,
        onDone: () {
          _markSeen(page);
          entry.remove();
          _entry = null;
        },
      ),
    );
    _entry = entry;
    overlay.insert(entry);
  }

  Rect? _locate(List<String> ids) {
    for (final id in ids) {
      final box = _targets[id]?.currentContext?.findRenderObject();
      if (box is RenderBox && box.attached && box.hasSize) {
        return box.localToGlobal(Offset.zero) & box.size;
      }
    }
    return null;
  }
}

/// Marks a widget the guide can point at.
class GuideTarget extends StatefulWidget {
  const GuideTarget({super.key, required this.id, required this.child});
  final String id;
  final Widget child;

  @override
  State<GuideTarget> createState() => _GuideTargetState();
}

class _GuideTargetState extends State<GuideTarget> {
  final _key = GlobalKey();

  @override
  Widget build(BuildContext context) {
    PageGuide.instance._targets[widget.id] = _key;
    return KeyedSubtree(key: _key, child: widget.child);
  }

  @override
  void dispose() {
    if (PageGuide.instance._targets[widget.id] == _key) {
      PageGuide.instance._targets.remove(widget.id);
    }
    super.dispose();
  }
}

/// Shows [page]'s guide shortly after this screen first appears.
class GuideTrigger extends StatefulWidget {
  const GuideTrigger({super.key, required this.page, required this.child});
  final String page;
  final Widget child;

  @override
  State<GuideTrigger> createState() => _GuideTriggerState();
}

class _GuideTriggerState extends State<GuideTrigger> {
  Timer? _timer;

  void _schedule() {
    _timer?.cancel();
    // Let page and cover animations settle before measuring targets.
    _timer = Timer(const Duration(milliseconds: 900), () {
      if (mounted) PageGuide.instance.maybeShow(context, widget.page);
    });
  }

  @override
  void initState() {
    super.initState();
    _schedule();
  }

  @override
  void didUpdateWidget(GuideTrigger oldWidget) {
    super.didUpdateWidget(oldWidget);
    if (oldWidget.page != widget.page) _schedule();
  }

  @override
  void dispose() {
    _timer?.cancel();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) => widget.child;
}

class _GuideOverlay extends StatefulWidget {
  const _GuideOverlay({
    required this.steps,
    required this.locate,
    required this.onDone,
  });
  final List<GuideStep> steps;
  final Rect? Function(List<String>) locate;
  final VoidCallback onDone;

  @override
  State<_GuideOverlay> createState() => _GuideOverlayState();
}

class _GuideOverlayState extends State<_GuideOverlay>
    with SingleTickerProviderStateMixin {
  int index = 0;
  late final _pulse = AnimationController(
    vsync: this,
    duration: const Duration(milliseconds: 900),
  )..repeat(reverse: true);

  @override
  void dispose() {
    _pulse.dispose();
    super.dispose();
  }

  void _next() {
    if (index + 1 < widget.steps.length) {
      setState(() => index++);
    } else {
      widget.onDone();
    }
  }

  @override
  Widget build(BuildContext context) {
    final step = widget.steps[index];
    final size = MediaQuery.sizeOf(context);
    final target = widget.locate(step.targets)?.inflate(6);
    final last = index + 1 == widget.steps.length;
    final card = Material(
      color: Colors.white,
      elevation: 6,
      borderRadius: BorderRadius.circular(16),
      child: Padding(
        padding: const EdgeInsets.fromLTRB(18, 14, 10, 6),
        child: Column(
          mainAxisSize: MainAxisSize.min,
          crossAxisAlignment: CrossAxisAlignment.start,
          children: [
            Row(
              children: [
                Container(
                  padding: const EdgeInsets.symmetric(
                    horizontal: 8,
                    vertical: 2,
                  ),
                  decoration: BoxDecoration(
                    color: PageGuide.orange.withValues(alpha: .14),
                    borderRadius: BorderRadius.circular(10),
                  ),
                  child: Text(
                    '${index + 1} / ${widget.steps.length}',
                    style: const TextStyle(
                      color: PageGuide.orange,
                      fontSize: 12,
                      fontWeight: FontWeight.w700,
                    ),
                  ),
                ),
                const SizedBox(width: 8),
                Expanded(
                  child: Text(
                    step.title,
                    style: const TextStyle(
                      fontSize: 16,
                      fontWeight: FontWeight.w700,
                    ),
                  ),
                ),
              ],
            ),
            const SizedBox(height: 8),
            Text(step.body, style: const TextStyle(height: 1.45)),
            Row(
              mainAxisAlignment: MainAxisAlignment.end,
              children: [
                if (!last)
                  TextButton(
                    onPressed: widget.onDone,
                    child: const Text('건너뛰기'),
                  ),
                FilledButton(
                  onPressed: _next,
                  style: FilledButton.styleFrom(
                    backgroundColor: PageGuide.orange,
                  ),
                  child: Text(last ? '알겠어요' : '다음'),
                ),
              ],
            ),
          ],
        ),
      ),
    );
    final width = (size.width - 32).clamp(0.0, 360.0);
    // Put the card below the target when it fits, otherwise above.
    final below = target == null || target.bottom + 190 < size.height;
    final top = target == null
        ? null
        : below
        ? (target.bottom + 12).clamp(12.0, size.height - 200)
        : null;
    final bottom = target != null && !below
        ? (size.height - target.top + 12).clamp(12.0, size.height - 200)
        : null;
    final left = target == null
        ? (size.width - width) / 2
        : (target.center.dx - width / 2).clamp(16.0, size.width - width - 16);
    return Stack(
      children: [
        Positioned.fill(
          child: GestureDetector(
            behavior: HitTestBehavior.opaque,
            onTap: _next,
            child: AnimatedBuilder(
              animation: _pulse,
              builder: (_, _) =>
                  CustomPaint(painter: _Spotlight(target, _pulse.value)),
            ),
          ),
        ),
        if (target == null)
          Center(
            child: SizedBox(width: width, child: card),
          )
        else
          Positioned(
            left: left,
            top: top,
            bottom: bottom,
            width: width,
            child: card,
          ),
      ],
    );
  }
}

class _Spotlight extends CustomPainter {
  const _Spotlight(this.target, this.pulse);
  final Rect? target;
  final double pulse;

  @override
  void paint(Canvas canvas, Size size) {
    final dim = Paint()..color = const Color(0x8c101820);
    final target = this.target;
    if (target == null) {
      canvas.drawRect(Offset.zero & size, dim);
      return;
    }
    final hole = RRect.fromRectAndRadius(target, const Radius.circular(12));
    canvas.drawPath(
      Path.combine(
        PathOperation.difference,
        Path()..addRect(Offset.zero & size),
        Path()..addRRect(hole),
      ),
      dim,
    );
    canvas.drawRRect(
      hole,
      Paint()..color = PageGuide.orange.withValues(alpha: .12 + .14 * pulse),
    );
    canvas.drawRRect(
      hole.inflate(2 + 3 * pulse),
      Paint()
        ..style = PaintingStyle.stroke
        ..strokeWidth = 3
        ..color = PageGuide.orange.withValues(alpha: .95 - .45 * pulse),
    );
  }

  @override
  bool shouldRepaint(_Spotlight oldDelegate) =>
      oldDelegate.target != target || oldDelegate.pulse != pulse;
}
