import 'package:material_ui/material_ui.dart';

import '../api.dart';
import '../studio/study_session.dart';
import '../studio/book_motion.dart';
import '../studio/notebook_model.dart';
import '../studio/notebook_screen.dart';
import '../studio/studio_art.dart';
import '../studio/sticker_memo.dart';
import '../studio_dialog.dart';
import 'collector_repository.dart';
import 'etri_demo.dart';
import 'collector_records.dart';
import 'collector_view_models.dart';
import 'diary_sharing.dart';

const _repository = CollectorRepository();

class CollectorCover extends StatelessWidget {
  const CollectorCover({super.key, required this.card, required this.onOpen});
  final CollectorCard card;
  final VoidCallback onOpen;

  @override
  Widget build(BuildContext context) => Card(
    color: Colors.white,
    child: ListTile(
      contentPadding: const EdgeInsets.all(10),
      leading: SizedBox(
        width: 46,
        height: 62,
        child: ExcludeSemantics(
          child: FittedBox(
            child: SizedBox(
              width: 230,
              height: 290,
              child: DiaryCover(title: card.title ?? card.name),
            ),
          ),
        ),
      ),
      title: Text(
        card.title ?? '${card.name}의 다이어리',
        style: const TextStyle(fontWeight: FontWeight.w700),
      ),
      subtitle: Text(card.name),
      trailing: const Icon(Icons.chevron_right),
      onTap: onOpen,
    ),
  );
}

Future<void> openCollectorDiary(
  BuildContext context,
  CollectorCard card,
) async {
  if (card.id == etriDemoCollector.id) {
    final etri = await EtriDemo.forAccount();
    if (context.mounted) await etri.openDiary(context);
    return;
  }
  await Navigator.push<void>(
    context,
    MaterialPageRoute(
      settings: const RouteSettings(name: 'public_diary'),
      builder: (_) => _CollectorDiary(card: card),
    ),
  );
}

class _CollectorDiary extends StatefulWidget {
  const _CollectorDiary({required this.card});
  final CollectorCard card;

  @override
  State<_CollectorDiary> createState() => _CollectorDiaryState();
}

class _CollectorDiaryState extends State<_CollectorDiary> {
  late final _model = CollectorDiaryViewModel(_repository, widget.card)..load();

  @override
  void dispose() {
    _model.dispose();
    super.dispose();
  }

  int _readingIndex = 0;
  bool _openedCover = false;

  NotebookDocument _readPage(Map<String, dynamic> page) {
    if (Api.demo && page['document'] is Map) {
      final key = page['page'] as String;
      return NotebookDocument(
        key.endsWith(':page:1') ? firstNotebookPage : key,
        Map<String, dynamic>.from(page['document']),
      );
    }
    final rows = [
      for (final raw in (page['rows'] as List? ?? const []).whereType<Map>())
        Map<String, dynamic>.from(raw),
    ];
    final key = page['page'] as String? ?? firstNotebookPage;
    return NotebookDocument(key.endsWith(':page:1') ? firstNotebookPage : key, {
      'paperStyle': page['paper_style'],
      'items': [
        for (final row in rows.where((row) => row['kind'] == 'sticker'))
          {
            ...row,
            'name':
                row['goods_title'] ??
                (row['caption'] == '' ? '스티커' : row['caption']),
            'preview': {'public_image': row['image_path']},
          },
      ],
      'diaryLayout': [
        for (final row in rows.where((row) => row['kind'] == 'photo'))
          {
            ...row,
            'file': {'public_image': row['image_path']},
            'tape': row['tape'] ?? 'none',
          },
      ],
    });
  }

  @override
  Widget build(BuildContext context) => ListenableBuilder(
    listenable: _model,
    builder: (context, _) {
      final data = _model.diary;
      final pages = (data?['pages'] as List?) ?? [data ?? const {}];
      NotebookDocument? pageAt(int offset) {
        final index = _readingIndex + offset;
        if (index < 0 || index >= pages.length) return null;
        return _readPage(Map<String, dynamic>.from(pages[index]));
      }

      final state = data?['state'];
      final ownDiary = data?['self'] == true;
      final guestbookCard = ownDiary && widget.card.browseReaderId == null
          ? null
          : widget.card;
      final browse = widget.card.browseReaderId != null;
      final open = !browse || _openedCover;
      final document = pageAt(0) ?? NotebookDocument(firstNotebookPage, null);
      final title = data?['title'] as String? ?? '${data?['name']}의 다이어리';
      return Scaffold(
        appBar: AppBar(title: const Text('공개 다이어리')),
        body: Center(
          child: ConstrainedBox(
            constraints: const BoxConstraints(maxWidth: 1160),
            child: data == null
                ? _model.error != null
                      ? Column(
                          mainAxisSize: MainAxisSize.min,
                          children: [
                            Text(Api.errorMessage(_model.error!)),
                            TextButton(
                              onPressed: _model.load,
                              child: const Text('다시 시도'),
                            ),
                          ],
                        )
                      : const CircularProgressIndicator()
                : StudioBookLayout(
                    title: title,
                    subtitle: open ? null : '표지 오른쪽을 왼쪽으로 끌어 펼쳐요.',
                    board: BookMotion(
                      title: title,
                      document: document,
                      previous: pageAt(-1),
                      next: pageAt(1),
                      before: pageAt(-2),
                      atFirstPage: _readingIndex == 0,
                      open: open,
                      onOpen: () async {
                        setState(() => _openedCover = true);
                        return true;
                      },
                      onClose: browse
                          ? () => setState(() => _openedCover = false)
                          : null,
                      canTurn: (direction) => pageAt(direction) != null,
                      onTurn: (direction) async {
                        StudySession.instance.action(
                          direction > 0 ? 'page_next' : 'page_previous',
                        );
                        if (pageAt(direction) == null) return false;
                        setState(() => _readingIndex += direction);
                        return true;
                      },
                      onItemLongPress: (item, photo, at) {
                        if (!photo) showStickerMemo(context, item, at);
                      },
                    ),
                    wide: MediaQuery.sizeOf(context).width >= 820,
                    after: MediaQuery.sizeOf(context).width >= 820
                        ? SizedBox(
                            width: 300,
                            child: StudioPanel(
                              child: GuestbookPage(
                                embedded: true,
                                card: guestbookCard,
                                readOnly: ownDiary,
                              ),
                            ),
                          )
                        : null,
                    footer: Column(
                      mainAxisSize: MainAxisSize.min,
                      crossAxisAlignment: CrossAxisAlignment.start,
                      children: [
                        if (_model.error != null)
                          Text(Api.errorMessage(_model.error!)),
                        if (pages.length > 1 && open) Text(document.pageLabel),
                        Wrap(
                          spacing: 8,
                          runSpacing: 6,
                          children: [
                            TextButton(
                              onPressed: () => Navigator.pop(context),
                              child: const Text('돌아가기'),
                            ),
                            if (MediaQuery.sizeOf(context).width < 820)
                              OutlinedButton(
                                onPressed: () => Navigator.push(
                                  context,
                                  MaterialPageRoute<void>(
                                    settings: const RouteSettings(
                                      name: 'guestbook',
                                    ),
                                    builder: (_) => GuestbookPage(
                                      card: guestbookCard,
                                      readOnly: ownDiary,
                                    ),
                                  ),
                                ),
                                child: const Text('방명록'),
                              ),
                            if (state == 'sent')
                              const FilledButton(
                                onPressed: null,
                                child: Text('친구 요청 보냄'),
                              ),
                            if (state == 'received')
                              FilledButton(
                                onPressed: _model.busy
                                    ? null
                                    : () => _model.accept(data['friendship']),
                                child: const Text('친구 요청 수락'),
                              ),
                            if (state == 'available' && data['self'] != true)
                              FilledButton(
                                onPressed: _model.busy ? null : _model.request,
                                child: const Text('친구 요청'),
                              ),
                          ],
                        ),
                      ],
                    ),
                  ),
          ),
        ),
      );
    },
  );
}

Future<void> openCollectorFriends(BuildContext context) => Navigator.push<void>(
  context,
  MaterialPageRoute(
    settings: const RouteSettings(name: 'friends'),
    builder: (_) => const CollectorFriends(),
  ),
);

/// Friend requests and friends; shown as the 친구 tab (with the app's
/// navigation) or pushed from the account page.
class CollectorFriends extends StatefulWidget {
  const CollectorFriends({super.key});

  @override
  State<CollectorFriends> createState() => _CollectorFriendsState();
}

class _CollectorFriendsState extends State<CollectorFriends> {
  late Future<List<Map<String, dynamic>>> _list = _load();
  late final _etri = EtriDemo.forAccount();

  Future<List<Map<String, dynamic>>> _load() async {
    final etri = await _etri;
    return [?etri.friend, ...await _repository.friends()];
  }

  bool _updating = false;

  void _refresh() => setState(() => _list = _load());

  Future<void> _respond(String thread, bool accept) async {
    if (_updating) return;
    setState(() => _updating = true);
    try {
      if (thread == etriDemoCollector.id) {
        StudySession.instance.action('friend_remove_or_decline');
        (await _etri).setFriend(false);
      } else {
        await _repository.respond(thread, accept);
      }
      if (mounted) _refresh();
    } catch (failure) {
      if (mounted) {
        ScaffoldMessenger.of(
          context,
        ).showSnackBar(SnackBar(content: Text(Api.errorMessage(failure))));
      }
    } finally {
      if (mounted) setState(() => _updating = false);
    }
  }

  @override
  Widget build(BuildContext context) => Scaffold(
    appBar: AppBar(
      title: const Text('친구 목록'),
      actions: [
        if (!Api.demo)
          IconButton(
            onPressed: () => chooseDiaryVisibility(context),
            icon: const Icon(Icons.auto_stories_outlined),
            tooltip: '다이어리 공개 범위',
          ),
        IconButton(
          onPressed: _refresh,
          icon: const Icon(Icons.refresh),
          tooltip: '새로고침',
        ),
      ],
    ),
    body: Center(
      child: ConstrainedBox(
        constraints: const BoxConstraints(maxWidth: 750),
        child: FutureBuilder(
          future: _list,
          builder: (context, snapshot) {
            if (snapshot.hasError) {
              return Text(Api.errorMessage(snapshot.error!));
            }
            if (!snapshot.hasData) return const CircularProgressIndicator();
            final rows = snapshot.data!;
            return rows.isEmpty
                ? const Text('아직 받은 친구 요청이나 친구가 없어요.')
                : ListView(
                    padding: const EdgeInsets.all(14),
                    children: [
                      for (final row in rows)
                        Card(
                          child: Padding(
                            padding: const EdgeInsets.all(12),
                            child: Column(
                              crossAxisAlignment: CrossAxisAlignment.start,
                              children: [
                                Text(
                                  row['name'],
                                  style: const TextStyle(
                                    fontWeight: FontWeight.w700,
                                  ),
                                ),
                                Wrap(
                                  spacing: 7,
                                  children: [
                                    if (row['state'] == 'received')
                                      FilledButton(
                                        onPressed: _updating
                                            ? null
                                            : () =>
                                                  _respond(row['thread'], true),
                                        child: const Text('수락'),
                                      ),
                                    if (row['state'] == 'sent')
                                      const Text('친구 요청 보냄'),
                                    if (row['state'] == 'accepted') ...[
                                      // Each diary this friend shows friends.
                                      for (final diary
                                          in (row['diaries'] as List? ??
                                                  const [])
                                              .cast<Map>())
                                        OutlinedButton.icon(
                                          onPressed: () => openCollectorDiary(
                                            context,
                                            CollectorCard(
                                              row['id'],
                                              row['name'],
                                              diary['title'] as String?,
                                              diary['reader_id'] as String?,
                                            ),
                                          ),
                                          icon: const Icon(
                                            Icons.auto_stories_outlined,
                                            size: 16,
                                          ),
                                          label: Text(
                                            diary['title'] as String? ?? '다이어리',
                                          ),
                                        ),
                                      if (row['published'] == true &&
                                          row['diaries'] == null)
                                        OutlinedButton(
                                          onPressed: () => openCollectorDiary(
                                            context,
                                            CollectorCard.fromJson(row),
                                          ),
                                          child: const Text('공개 다이어리'),
                                        ),
                                    ],
                                    TextButton(
                                      onPressed: _updating
                                          ? null
                                          : () async {
                                              final confirmed =
                                                  await showStudioDialog<bool>(
                                                    context: context,
                                                    builder: (dialog) =>
                                                        AlertDialog(
                                                          title: Text(
                                                            row['state'] ==
                                                                    'accepted'
                                                                ? '친구 관계를 끊을까요?'
                                                                : '친구 요청을 닫을까요?',
                                                          ),
                                                          actions: [
                                                            TextButton(
                                                              onPressed: () =>
                                                                  Navigator.pop(
                                                                    dialog,
                                                                    false,
                                                                  ),
                                                              child: const Text(
                                                                '취소',
                                                              ),
                                                            ),
                                                            FilledButton(
                                                              onPressed: () =>
                                                                  Navigator.pop(
                                                                    dialog,
                                                                    true,
                                                                  ),
                                                              child: const Text(
                                                                '확인',
                                                              ),
                                                            ),
                                                          ],
                                                        ),
                                                  );
                                              if (confirmed == true &&
                                                  mounted) {
                                                await _respond(
                                                  row['thread'],
                                                  false,
                                                );
                                              }
                                            },
                                      child: Text(
                                        row['state'] == 'accepted'
                                            ? '친구 끊기'
                                            : row['state'] == 'sent'
                                            ? '요청 취소'
                                            : '거절',
                                      ),
                                    ),
                                  ],
                                ),
                              ],
                            ),
                          ),
                        ),
                    ],
                  );
          },
        ),
      ),
    ),
  );
}
