import 'dart:async';

import 'package:material_ui/material_ui.dart';

import '../api.dart';
import '../studio/book_board.dart';
import '../studio/notebook_model.dart';
import '../studio/notebook_screen.dart';
import '../studio/studio_shell.dart';
import '../studio/studio_art.dart';
import '../studio/sticker_memo.dart';
import '../studio_dialog.dart';
import 'collector_repository.dart';
import 'collector_records.dart';
import 'collector_view_models.dart';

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

Future<void> openCollectorDiary(BuildContext context, CollectorCard card) =>
    Navigator.push<void>(
      context,
      MaterialPageRoute(builder: (_) => _CollectorDiary(card: card)),
    );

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

  Future<void> _chooseGoods(
    BuildContext context,
    List<Map> options,
    Map data,
  ) async {
    final choice = await showStudioDialog<Map>(
      context: context,
      builder: (dialog) => SimpleDialog(
        title: const Text('어떤 굿즈가 궁금한가요?'),
        children: [
          for (final row in options)
            SimpleDialogOption(
              onPressed: () => Navigator.pop(dialog, row),
              child: Text(row['goods_title']),
            ),
        ],
      ),
    );
    if (!context.mounted || choice == null) return;
    await openCollectorChat(
      context,
      widget.card.name,
      data['friendship'],
      goods: (
        slot: choice['slot'] as int,
        revision: data['revision'] as String,
        title: choice['goods_title'] as String,
      ),
    );
  }

  @override
  Widget build(BuildContext context) => ListenableBuilder(
    listenable: _model,
    builder: (context, _) {
      final data = _model.diary;
      final rows = List<Map>.from(data?['rows'] ?? []);
      final goods = rows.where((row) => row['goods_title'] is String).toList();
      final state = data?['state'];
      final ownDiary = data?['self'] == true;
      final guestbookCard = ownDiary && widget.card.browseReaderId == null
          ? null
          : widget.card;
      final document = NotebookDocument('public', {
        'items': [
          for (final row in rows.where((row) => row['kind'] == 'sticker'))
            {
              ...row,
              'preview': {'public_image': row['image_path']},
            },
        ],
        'diaryLayout': [
          for (final row in rows.where((row) => row['kind'] == 'photo'))
            {
              ...row,
              'file': {'public_image': row['image_path']},
              'tape': 'none',
            },
        ],
      });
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
                    title: data['title'] as String? ?? '${data['name']}의 다이어리',
                    board: BookBoard(
                      document: document,
                      strength: .3,
                      light: const Offset(-.25, -.35),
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
                            if (state == 'accepted') ...[
                              OutlinedButton(
                                onPressed: () => openCollectorChat(
                                  context,
                                  widget.card.name,
                                  data['friendship'],
                                ),
                                child: const Text('대화'),
                              ),
                              if (goods.isNotEmpty &&
                                  widget.card.browseReaderId == null)
                                FilledButton(
                                  onPressed: () =>
                                      _chooseGoods(context, goods, data),
                                  child: const Text('굿즈 질문'),
                                ),
                            ],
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

Future<void> openCollectorsInbox(BuildContext context) => Navigator.push<void>(
  context,
  MaterialPageRoute(builder: (_) => const _CollectorInbox()),
);

class _CollectorInbox extends StatefulWidget {
  const _CollectorInbox();

  @override
  State<_CollectorInbox> createState() => _CollectorInboxState();
}

class _CollectorInboxState extends State<_CollectorInbox> {
  late Future<List<Map<String, dynamic>>> _list = _repository.friends();
  bool _updating = false;

  void _refresh() => setState(() => _list = _repository.friends());

  Future<void> _respond(String thread, bool accept) async {
    if (_updating) return;
    setState(() => _updating = true);
    try {
      await _repository.respond(thread, accept);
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
      title: const Text('친구와 대화'),
      actions: [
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
                                      FilledButton(
                                        onPressed: () => openCollectorChat(
                                          context,
                                          row['name'],
                                          row['thread'],
                                        ),
                                        child: const Text('대화 열기'),
                                      ),
                                      if (row['published'] == true)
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

Future<void> openCollectorChat(
  BuildContext context,
  String name,
  String thread, {
  GoodsAttachment? goods,
}) => Navigator.push<void>(
  context,
  MaterialPageRoute(
    builder: (_) => _CollectorChat(name: name, thread: thread, goods: goods),
  ),
);

class _CollectorChat extends StatefulWidget {
  const _CollectorChat({required this.name, required this.thread, this.goods});
  final String name, thread;
  final GoodsAttachment? goods;

  @override
  State<_CollectorChat> createState() => _CollectorChatState();
}

class _CollectorChatState extends State<_CollectorChat> {
  final _field = TextEditingController();
  late final _model = CollectorChatViewModel(
    _repository,
    widget.thread,
    widget.goods,
  );
  Timer? _poll;

  @override
  void initState() {
    super.initState();
    _model.refresh();
    _poll = Timer.periodic(const Duration(seconds: 5), (_) {
      if (ModalRoute.of(context)?.isCurrent == true && !_model.sending) {
        _model.refresh();
      }
    });
  }

  @override
  void dispose() {
    _poll?.cancel();
    _field.dispose();
    _model.dispose();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) => Scaffold(
    appBar: AppBar(title: Text('${widget.name}님과 대화')),
    body: SafeArea(
      child: Center(
        child: ConstrainedBox(
          constraints: const BoxConstraints(maxWidth: 820),
          child: ListenableBuilder(
            listenable: _model,
            builder: (context, _) => Column(
              children: [
                if (_model.error != null)
                  Padding(
                    padding: const EdgeInsets.all(10),
                    child: Text(Api.errorMessage(_model.error!)),
                  ),
                Expanded(
                  child: _model.messages.isEmpty
                      ? Center(
                          child: Text(
                            _model.loading
                                ? '대화를 불러오고 있어요.'
                                : '궁금한 굿즈에 대해 물어보세요.',
                          ),
                        )
                      : ListView(
                          reverse: true,
                          padding: const EdgeInsets.all(14),
                          children: [
                            for (final message in _model.messages.reversed)
                              Align(
                                alignment: message['own'] == true
                                    ? Alignment.centerRight
                                    : Alignment.centerLeft,
                                child: ConstrainedBox(
                                  constraints: const BoxConstraints(
                                    maxWidth: 480,
                                  ),
                                  child: Card(
                                    color: message['own'] == true
                                        ? studioSelection
                                        : Colors.white,
                                    child: Padding(
                                      padding: const EdgeInsets.all(12),
                                      child: Column(
                                        mainAxisSize: MainAxisSize.min,
                                        crossAxisAlignment:
                                            CrossAxisAlignment.start,
                                        children: [
                                          if (message['goods_title'] != null)
                                            Text(
                                              message['goods_title'],
                                              style: const TextStyle(
                                                fontWeight: FontWeight.w700,
                                              ),
                                            ),
                                          SelectionArea(
                                            child: Text(message['text']),
                                          ),
                                        ],
                                      ),
                                    ),
                                  ),
                                ),
                              ),
                            if (_model.hasMore)
                              TextButton(
                                onPressed: _model.loading
                                    ? null
                                    : () => _model.refresh(previous: true),
                                child: const Text('이전 대화 더 보기'),
                              ),
                          ],
                        ),
                ),
                if (_model.goods case final goods?)
                  InputChip(
                    label: Text(goods.title, overflow: TextOverflow.ellipsis),
                    onDeleted: _model.sending ? null : _model.removeGoods,
                  ),
                Padding(
                  padding: const EdgeInsets.all(12),
                  child: Row(
                    crossAxisAlignment: CrossAxisAlignment.start,
                    children: [
                      Expanded(
                        child: TextField(
                          controller: _field,
                          enabled: !_model.sending,
                          maxLength: 1000,
                          maxLines: 3,
                          minLines: 1,
                          decoration: const InputDecoration(labelText: '메시지'),
                        ),
                      ),
                      const SizedBox(width: 8),
                      FilledButton(
                        onPressed: _model.sending
                            ? null
                            : () async {
                                if (await _model.send(_field.text) && mounted) {
                                  _field.clear();
                                }
                              },
                        child: const Text('보내기'),
                      ),
                    ],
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
