import 'study_session.dart';
import 'package:material_ui/material_ui.dart';

import '../api.dart';
import '../collectors/collector_repository.dart';
import '../collectors/collector_screens.dart';
import '../collectors/collector_view_models.dart';
import '../studio_dialog.dart';
import 'book_motion.dart';
import 'notebook_model.dart';
import 'notebook_repository.dart';
import 'notebook_screen.dart';
import 'page_guide.dart';
import 'sticker_memo.dart';

const _samples = [
  (title: '김입덕의 다이어리', asset: 'ipduk', name: '김입덕'),
  (title: '김입덕 친구의 다이어리', asset: 'ipduk-friend', name: '김입덕의 친구'),
];

class BrowseNotebooks extends StatefulWidget {
  const BrowseNotebooks({super.key, required this.wide});
  final bool wide;

  @override
  State<BrowseNotebooks> createState() => _BrowseNotebooksState();
}

class _BrowseNotebooksState extends State<BrowseNotebooks> {
  var _model = BrowseViewModel(const CollectorRepository());
  var _session = Api.token;
  bool _choosing = false;
  bool get _canBrowse =>
      Api.demo || (Api.token.isNotEmpty && !Api.token.startsWith('guest.'));

  @override
  void initState() {
    super.initState();
    if (_canBrowse) _model.load();
  }

  @override
  void didUpdateWidget(BrowseNotebooks oldWidget) {
    super.didUpdateWidget(oldWidget);
    if (_session == Api.token) return;
    _session = Api.token;
    _model.dispose();
    _model = BrowseViewModel(const CollectorRepository());
    if (_canBrowse) _model.load();
  }

  @override
  void dispose() {
    _model.dispose();
    super.dispose();
  }

  Future<String?> _pickBook(List<Map<String, dynamic>> books) =>
      showStudioDialog<String>(
        context: context,
        builder: (dialog) => SimpleDialog(
          title: const Text('공개할 다이어리'),
          children: [
            for (final book in books)
              SimpleDialogOption(
                onPressed: () => Navigator.pop(dialog, book['id'] as String),
                child: Text(book['title'] as String),
              ),
          ],
        ),
      );

  Future<bool> _confirmShare(String title) async =>
      await showStudioDialog<bool>(
        context: context,
        builder: (dialog) => AlertDialog(
          title: Text('$title 전체 공개'),
          content: Text(
            Api.demo
                ? '현재 게시한 모든 장을 이 브라우저의 훔쳐보기에 표시해요. 새로 편집한 내용은 다시 공개할 때 반영돼요.'
                : '현재 게시한 모든 장의 사진·스티커·메모와 닉네임이 훔쳐보기에서 회원에게 보여요. 새로 편집한 내용은 다시 공개할 때 반영돼요.',
          ),
          actions: [
            TextButton(
              onPressed: () => Navigator.pop(dialog, false),
              child: const Text('취소'),
            ),
            FilledButton(
              onPressed: () => Navigator.pop(dialog, true),
              child: const Text('다이어리 전체 공개'),
            ),
          ],
        ),
      ) ??
      false;

  Future<void> _publish() async {
    StudySession.instance.action('browse_publish');
    if (_choosing) return;
    setState(() => _choosing = true);
    final session = _session;
    final repository = NotebookRepository();
    try {
      final books = await repository.books();
      if (!mounted) return;
      final id = await _pickBook(books);
      if (id == null || !mounted) return;
      final title =
          books.firstWhere((book) => book['id'] == id)['title'] as String;
      if (await _confirmShare(title) && mounted && session == _session) {
        await _model.publish(id);
      }
    } catch (error) {
      if (mounted) {
        ScaffoldMessenger.of(
          context,
        ).showSnackBar(SnackBar(content: Text(Api.errorMessage(error))));
      }
    } finally {
      if (mounted) setState(() => _choosing = false);
    }
  }

  @override
  Widget build(BuildContext context) => ListenableBuilder(
    listenable: _model,
    builder: (context, _) => _listing(context),
  );

  Widget _listing(BuildContext context) => ListView(
    padding: EdgeInsets.all(widget.wide ? 24 : 12),
    children: [
      Text(
        '훔쳐보기',
        style: Theme.of(
          context,
        ).textTheme.headlineSmall?.copyWith(fontWeight: FontWeight.w700),
      ),
      const SizedBox(height: 6),
      if (_canBrowse) ...[
        Align(
          alignment: Alignment.centerLeft,
          child: GuideTarget(
            id: 'browse.publish',
            child: FilledButton.icon(
              onPressed: _model.busy || _choosing ? null : _publish,
              icon: const Icon(Icons.auto_stories_outlined),
              label: const Text('내 다이어리 공개하기'),
            ),
          ),
        ),
        if (_model.busy) const LinearProgressIndicator(),
        if (_model.error != null)
          ListTile(
            title: Text(Api.errorMessage(_model.error!)),
            trailing: TextButton(
              onPressed: _model.load,
              child: const Text('다시 시도'),
            ),
          ),
        for (final entry in _model.cards)
          Row(
            children: [
              Expanded(
                child: CollectorCover(
                  card: entry.card,
                  onOpen: () => openCollectorDiary(context, entry.card),
                ),
              ),
              if (entry.own)
                TextButton(
                  onPressed: _model.busy
                      ? null
                      : () {
                          StudySession.instance.action('browse_withdraw');
                          _model.withdraw(entry.card);
                        },
                  child: const Text('공개 끄기'),
                ),
            ],
          ),
        const SizedBox(height: 18),
      ] else if (!Api.demo)
        const Padding(
          padding: EdgeInsets.only(bottom: 12),
          child: Text('회원으로 로그인하면 공개 다이어리를 보거나 내 다이어리를 공유할 수 있어요.'),
        ),
      const Text('공개 샘플 다이어리'),
      const SizedBox(height: 16),
      Wrap(
        spacing: 12,
        runSpacing: 12,
        children: [
          for (final (index, sample) in _samples.indexed)
            SizedBox(
              width: widget.wide ? 252 : double.infinity,
              child: StudioPanel(
                child: InkWell(
                  onTap: () => Navigator.push<void>(
                    context,
                    MaterialPageRoute(
                      settings: const RouteSettings(name: 'sample_diary'),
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

Future<void> openEtriDemoNotebook(
  BuildContext context, {
  WidgetBuilder? guestbook,
}) => Navigator.push<void>(
  context,
  MaterialPageRoute(
    settings: const RouteSettings(name: 'sample_diary'),
    builder: (_) =>
        _SampleReader(index: 1, title: 'ETRI 더미 다이어리', guestbook: guestbook),
  ),
);

class _SampleReader extends StatefulWidget {
  const _SampleReader({required this.index, this.title, this.guestbook});
  final WidgetBuilder? guestbook;
  final String? title;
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
              'name': index == 0 ? sample.name : '전타쿠',
              'preview':
                  'assets/samples/${index == 0 ? sample.asset : 'jeontaku'}.png',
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
              title: widget.title ?? sample.title,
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
                  StudySession.instance.action(
                    direction > 0 ? 'page_next' : 'page_previous',
                  );
                  final next = page + direction;
                  if (next < 0 || next > 1) return false;
                  setState(() => page = next);
                  return true;
                },
              ),
              footer: Row(
                children: [
                  if (open) Expanded(child: Text(doc.pageLabel)),
                  if (widget.guestbook case final WidgetBuilder guestbook)
                    TextButton(
                      onPressed: () => Navigator.push<void>(
                        context,
                        MaterialPageRoute(
                          settings: const RouteSettings(name: 'guestbook'),
                          builder: guestbook,
                        ),
                      ),
                      child: const Text('방명록'),
                    ),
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
