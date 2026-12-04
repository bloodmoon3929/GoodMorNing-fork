import 'package:material_ui/material_ui.dart';

import '../api.dart';
import 'collector_repository.dart';
import 'collector_screens.dart';

class GuestbookPage extends StatefulWidget {
  const GuestbookPage({
    super.key,
    this.card,
    this.embedded = false,
    this.readOnly = false,
  });

  /// Drawn as a panel beside a diary instead of its own screen.
  final bool embedded, readOnly;

  /// An omitted card opens the signed-in collector's own guestbook.
  final CollectorCard? card;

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
    load();
  }

  @override
  void dispose() {
    note.dispose();
    super.dispose();
  }

  Future<void> load({String? value}) async {
    if (working) return;
    setState(() {
      working = true;
      failure = null;
    });
    try {
      final data = value == null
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
              FilledButton(
                onPressed: working
                    ? null
                    : () {
                        final value = note.text.trim();
                        if (value.isNotEmpty) load(value: value);
                      },
                child: Text(hasOwnNote ? '인사 수정' : '인사 남기기'),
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
        if (entries?.isEmpty == true) const Text('아직 남긴 인사가 없어요.'),
        for (final entry in entries ?? const [])
          ListTile(
            contentPadding: EdgeInsets.zero,
            title: Text(entry['name']),
            subtitle: Text(
              widget.card == null && entry['diary_title'] is String
                  ? '${entry['note']}\n· ${entry['diary_title']}'
                  : entry['note'],
            ),
          ),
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

class DiaryVisitsPage extends StatelessWidget {
  DiaryVisitsPage({super.key});
  final _visits = Api.get('/api/collectors/visits');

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
            final rows = List<Map<String, dynamic>>.from(snapshot.data as List);
            if (rows.isEmpty) return const Text('아직 방문한 다이어리가 없어요.');
            return ListView(
              padding: const EdgeInsets.all(16),
              children: [
                for (final row in rows)
                  ListTile(
                    leading: const Icon(Icons.auto_stories_outlined),
                    title: Text(row['name']),
                    subtitle: Text(
                      MaterialLocalizations.of(context).formatShortDate(
                        DateTime.parse(row['visited_at']).toLocal(),
                      ),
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
