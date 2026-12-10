import '../studio/study_session.dart';
import 'friend_alerts.dart';
import 'package:material_ui/material_ui.dart';

import '../api.dart';
import 'etri_demo.dart';
import 'collector_repository.dart';
import 'collector_screens.dart';
import 'collector_profile.dart';

class GuestbookPage extends StatefulWidget {
  const GuestbookPage({
    super.key,
    this.card,
    this.embedded = false,
    this.readOnly = false,
    this.localNotes,
  });

  /// Drawn as a panel beside a diary instead of its own screen.
  final bool embedded, readOnly;

  /// An omitted card opens the signed-in collector's own guestbook.
  final CollectorCard? card;
  final Map<String, dynamic> Function(String?)? localNotes;

  @override
  State<GuestbookPage> createState() => _GuestbookPageState();
}

class _GuestbookPageState extends State<GuestbookPage> {
  final note = TextEditingController();
  List<Map<String, dynamic>>? entries;
  String? failure;
  bool working = false;
  bool hasOwnNote = false;
  String get path => widget.card == null
      ? '/api/collectors/guestbook'
      : '/api/collectors/diaries/${widget.card!.readerId}/guestbook';

  @override
  void initState() {
    super.initState();
    // Opening my own guestbook counts its notes as seen.
    if (widget.card == null && widget.localNotes == null) {
      FriendAlerts.instance.markNotesSeen();
    }
    load();
  }

  @override
  void dispose() {
    note.dispose();
    super.dispose();
  }

  Future<void> load({String? value}) async {
    if (value != null) {
      StudySession.instance.action(
        value.isEmpty ? 'guestbook_delete' : 'guestbook_save',
      );
    }
    if (working) return;
    setState(() {
      working = true;
      failure = null;
    });
    try {
      final local = widget.localNotes;
      final data = local != null
          ? local(value)
          : value == null
          ? await Api.get(path)
          : await Api.post(path, {'note': value});
      if (!mounted) return;
      final own = data['own_note'] as String? ?? '';
      setState(() {
        entries = List<Map<String, dynamic>>.from(data['entries']);
        note.text = own;
        hasOwnNote = own.isNotEmpty;
      });
    } catch (error) {
      if (mounted) setState(() => failure = Api.errorMessage(error));
    } finally {
      if (mounted) setState(() => working = false);
    }
  }

  @override
  Widget build(BuildContext context) {
    final body = ListView(
      padding: EdgeInsets.all(widget.embedded ? 12 : 20),
      children: [
        if (widget.embedded)
          Text(
            '이 다이어리의 방명록',
            style: Theme.of(
              context,
            ).textTheme.titleMedium?.copyWith(fontWeight: FontWeight.w700),
          ),
        if (working) const LinearProgressIndicator(),
        if (failure case final String error) ...[
          const SizedBox(height: 12),
          Text(error),
          if (entries == null)
            TextButton(
              onPressed: working ? null : load,
              child: const Text('다시 시도'),
            ),
        ],
        if (widget.card != null && !widget.readOnly && entries != null) ...[
          const SizedBox(height: 10),
          TextField(
            controller: note,
            maxLength: 300,
            maxLines: 3,
            enabled: !working,
            decoration: const InputDecoration(labelText: '방문 인사'),
          ),
          Wrap(
            spacing: 8,
            children: [
              ValueListenableBuilder<TextEditingValue>(
                valueListenable: note,
                builder: (_, draft, _) => FilledButton(
                  onPressed: working || draft.text.trim().isEmpty
                      ? null
                      : () => load(value: draft.text.trim()),
                  child: Text(hasOwnNote ? '인사 수정' : '인사 남기기'),
                ),
              ),
              if (hasOwnNote)
                TextButton(
                  onPressed: working ? null : () => load(value: ''),
                  child: const Text('내 인사 지우기'),
                ),
            ],
          ),
          const Divider(height: 30),
        ],
        if (entries case final List<Map<String, dynamic>> notes)
          _GuestbookBoard(notes: notes, showDiaryTitles: widget.card == null),
      ],
    );
    if (widget.embedded) return body;
    return Scaffold(
      appBar: AppBar(
        title: Text(
          widget.card == null ? '내 방명록' : '${widget.card!.name}의 방명록',
        ),
      ),
      body: Center(
        child: ConstrainedBox(
          constraints: const BoxConstraints(maxWidth: 620),
          child: body,
        ),
      ),
    );
  }
}

class _GuestbookBoard extends StatelessWidget {
  const _GuestbookBoard({required this.notes, required this.showDiaryTitles});

  final List<Map<String, dynamic>> notes;
  final bool showDiaryTitles;

  @override
  Widget build(BuildContext context) => Container(
    padding: const EdgeInsets.all(16),
    decoration: BoxDecoration(
      color: const Color(0xffc09367),
      border: Border.all(color: const Color(0xff895b39), width: 5),
      borderRadius: BorderRadius.circular(16),
    ),
    child: LayoutBuilder(
      builder: (context, size) {
        final columns = size.maxWidth > 385 ? 2 : 1;
        final width = (size.maxWidth - (columns - 1) * 16) / columns;
        if (notes.isEmpty) {
          return const Padding(
            padding: EdgeInsets.symmetric(vertical: 22),
            child: Center(child: Text('아직 남긴 인사가 없어요.')),
          );
        }
        return Wrap(
          spacing: 16,
          runSpacing: 17,
          children: [
            for (final (index, entry) in notes.indexed)
              SizedBox(
                width: width,
                child: _PostIt(
                  entry: entry,
                  index: index,
                  showDiaryTitle: showDiaryTitles,
                ),
              ),
          ],
        );
      },
    ),
  );
}

class _PostIt extends StatelessWidget {
  const _PostIt({
    required this.entry,
    required this.index,
    required this.showDiaryTitle,
  });

  final Map<String, dynamic> entry;
  final int index;
  final bool showDiaryTitle;

  @override
  Widget build(BuildContext context) => Transform.rotate(
    angle: index.isEven ? -.017 : .022,
    child: DecoratedBox(
      decoration: BoxDecoration(
        color: const [
          Color(0xffffe8a3),
          Color(0xffe5efd0),
          Color(0xffffdfe2),
          Color(0xffdcebf8),
        ][index % 4],
        borderRadius: const BorderRadius.only(bottomRight: Radius.circular(14)),
        boxShadow: const [
          BoxShadow(
            color: Color(0x443f2613),
            blurRadius: 7,
            offset: Offset(2, 5),
          ),
        ],
      ),
      child: Padding(
        padding: const EdgeInsets.fromLTRB(14, 9, 14, 14),
        child: Column(
          crossAxisAlignment: CrossAxisAlignment.start,
          children: [
            const Center(
              child: Icon(Icons.push_pin, size: 17, color: Color(0xffa75240)),
            ),
            const SizedBox(height: 9),
            Text(
              entry['note'],
              style: const TextStyle(
                fontSize: 15,
                height: 1.5,
                color: Color(0xff433728),
              ),
            ),
            const SizedBox(height: 12),
            TextButton(
              style: TextButton.styleFrom(
                foregroundColor: const Color(0xff514132),
                minimumSize: const Size(0, 40),
                padding: EdgeInsets.zero,
              ),
              onPressed: () => openCollectorProfile(
                context,
                name: entry['name'] as String,
                publicId: entry['author_id'] as String?,
              ),
              child: Text(
                entry['own'] == true
                    ? '${entry['name']} · 내 인사'
                    : entry['name'],
              ),
            ),
            if (entry['diary_title'] case final String title
                when showDiaryTitle)
              Text(
                title,
                style: const TextStyle(color: Color(0xff514132), fontSize: 12),
              ),
          ],
        ),
      ),
    ),
  );
}

class DiaryVisitsPage extends StatelessWidget {
  DiaryVisitsPage({super.key});
  final _visits = _load();

  static Future<List<Map<String, dynamic>>> _load() async {
    final etri = await EtriDemo.forAccount();
    final rows = List<Map<String, dynamic>>.from(
      await Api.get('/api/collectors/visits') as List,
    );
    if (etri.visit case final visit?) rows.add(visit);
    rows.sort(
      (a, b) => DateTime.parse(
        b['visited_at'],
      ).compareTo(DateTime.parse(a['visited_at'])),
    );
    return rows;
  }

  @override
  Widget build(BuildContext context) => Scaffold(
    appBar: AppBar(title: const Text('방문한 다이어리')),
    body: Center(
      child: ConstrainedBox(
        constraints: const BoxConstraints(maxWidth: 620),
        child: FutureBuilder(
          future: _visits,
          builder: (context, snapshot) {
            if (snapshot.hasError) {
              return Text(Api.errorMessage(snapshot.error!));
            }
            if (!snapshot.hasData) return const CircularProgressIndicator();
            final rows = snapshot.data!;
            if (rows.isEmpty) return const Text('아직 방문한 다이어리가 없어요.');
            return ListView(
              padding: const EdgeInsets.all(16),
              children: [
                for (final row in rows)
                  ListTile(
                    leading: const Icon(Icons.auto_stories_outlined),
                    title: Text(row['title'] ?? row['name']),
                    subtitle: Text(
                      [
                        if (row['title'] != null) row['name'] as String,
                        MaterialLocalizations.of(context).formatShortDate(
                          DateTime.parse(row['visited_at']).toLocal(),
                        ),
                      ].join(' · '),
                    ),
                    trailing: row['available'] == true
                        ? const Icon(Icons.chevron_right)
                        : const Text('열람 종료'),
                    onTap: row['available'] == true
                        ? () => openCollectorDiary(
                            context,
                            CollectorCard.fromJson(row),
                          )
                        : null,
                  ),
              ],
            );
          },
        ),
      ),
    ),
  );
}
