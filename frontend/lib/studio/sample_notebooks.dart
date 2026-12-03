import 'package:material_ui/material_ui.dart';

import 'book_motion.dart';
import 'notebook_model.dart';
import 'notebook_screen.dart';
import 'sticker_memo.dart';

const _samples = [
  (title: '포치타의 다이어리', asset: 'pochita'),
  (title: '디무의 다이어리', asset: 'dimoo'),
];

class SampleNotebooks extends StatelessWidget {
  const SampleNotebooks({super.key, required this.wide});
  final bool wide;

  @override
  Widget build(BuildContext context) => ListView(
    padding: EdgeInsets.all(wide ? 24 : 12),
    children: [
      Text(
        '훔쳐보기',
        style: Theme.of(
          context,
        ).textTheme.headlineSmall?.copyWith(fontWeight: FontWeight.w700),
      ),
      const SizedBox(height: 6),
      const Text('공개 샘플 다이어리'),
      const SizedBox(height: 16),
      Wrap(
        spacing: 12,
        runSpacing: 12,
        children: [
          for (final (index, sample) in _samples.indexed)
            SizedBox(
              width: wide ? 252 : double.infinity,
              child: StudioPanel(
                child: InkWell(
                  onTap: () => Navigator.push<void>(
                    context,
                    MaterialPageRoute(
                      builder: (_) => _SampleReader(index: index),
                    ),
                  ),
                  child: Row(
                    children: [
                      Container(
                        width: 78,
                        height: 100,
                        padding: const EdgeInsets.all(8),
                        decoration: BoxDecoration(
                          color: const Color(0xffe3ccb1),
                          borderRadius: BorderRadius.circular(8),
                          border: const Border(
                            left: BorderSide(
                              width: 7,
                              color: Color(0xffa18062),
                            ),
                          ),
                        ),
                        child: Image.asset(
                          'assets/samples/${sample.asset}.png',
                        ),
                      ),
                      const SizedBox(width: 12),
                      Expanded(
                        child: Text(
                          sample.title,
                          style: const TextStyle(fontWeight: FontWeight.w700),
                        ),
                      ),
                    ],
                  ),
                ),
              ),
            ),
        ],
      ),
    ],
  );
}

class _SampleReader extends StatefulWidget {
  const _SampleReader({required this.index});
  final int index;

  @override
  State<_SampleReader> createState() => _SampleReaderState();
}

class _SampleReaderState extends State<_SampleReader> {
  int page = 0;
  bool open = false;

  @override
  Widget build(BuildContext context) {
    final sample = _samples[widget.index];
    NotebookDocument pageAt(int index) =>
        NotebookDocument(index == 0 ? firstNotebookPage : 'page:${index + 1}', {
          'items': [
            {
              'name': index == 0 ? sample.title.split('의').first : '토끼인형',
              'preview':
                  'assets/samples/${index == 0 ? sample.asset : 'rabbit'}.png',
              'x': 56,
              'y': 50,
              'size': 34,
              'rotation': 8,
            },
          ],
          'diaryLayout': [
            {
              'file': index == 0
                  ? 'assets/brand/photocard.png'
                  : 'assets/samples/photozone.jpg',
              'caption': index == 0 ? sample.title : '포토존에서',
              'tape': index == 0 ? 'kraft' : 'mint',
              'x': 12,
              'y': 12,
              'size': 42,
              'rotation': -8,
            },
          ],
        });
    final doc = pageAt(page);
    return Scaffold(
      appBar: AppBar(title: const Text('공개 샘플 읽기')),
      body: SafeArea(
        child: Center(
          child: ConstrainedBox(
            constraints: const BoxConstraints(maxWidth: 1120),
            child: StudioBookLayout(
              title: sample.title,
              wide: MediaQuery.sizeOf(context).width >= 820,
              board: BookMotion(
                document: doc,
                previous: page > 0 ? pageAt(page - 1) : null,
                next: page < 1 ? pageAt(page + 1) : null,
                atFirstPage: page == 0,
                onClose: () => setState(() => open = false),
                onItemLongPress: (item, photo, at) {
                  if (!photo) showStickerMemo(context, item, at);
                },
                open: open,
                onOpen: () async {
                  setState(() => open = true);
                  return true;
                },
                canTurn: (direction) =>
                    (page + direction).clamp(0, 1) == page + direction,
                onTurn: (direction) async {
                  final next = page + direction;
                  if (next < 0 || next > 1) return false;
                  setState(() => page = next);
                  return true;
                },
              ),
              footer: Row(
                children: [
                  if (open) Expanded(child: Text(doc.pageLabel)),
                  TextButton(
                    onPressed: () => Navigator.pop(context),
                    child: const Text('목록으로'),
                  ),
                ],
              ),
            ),
          ),
        ),
      ),
    );
  }
}
