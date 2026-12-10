import 'package:material_ui/material_ui.dart';

import '../api.dart';
import '../studio_dialog.dart';
import 'collector_repository.dart';

/// Which of my diaries one audience may see: nearby collectors on the radar
/// ([radar] true) or accepted friends. The two are chosen separately, so a
/// diary can be on the radar, for friends, both or neither. Showing a diary
/// shares it as it is now; later edits follow when its pages are published.
class DiarySharingList extends StatefulWidget {
  const DiarySharingList({super.key, required this.radar});
  final bool radar;

  @override
  State<DiarySharingList> createState() => _DiarySharingListState();
}

class _DiarySharingListState extends State<DiarySharingList> {
  static const _repository = CollectorRepository();
  List<Map<String, dynamic>>? _rows;
  String? _failure, _saving;

  String get _field => widget.radar ? 'radar' : 'friends';

  @override
  void initState() {
    super.initState();
    _load();
  }

  Future<void> _load() async {
    try {
      final rows = await _repository.sharing();
      if (mounted) setState(() => _rows = rows);
    } catch (error) {
      if (mounted) setState(() => _failure = Api.errorMessage(error));
    }
  }

  Future<void> _toggle(Map<String, dynamic> row, bool shown) async {
    final book = row['book'] as String;
    setState(() {
      _saving = book;
      _failure = null;
    });
    try {
      final rows = await _repository.share(
        book,
        friends: widget.radar ? row['friends'] == true : shown,
        radar: widget.radar ? shown : row['radar'] == true,
      );
      if (mounted) setState(() => _rows = rows);
    } catch (error) {
      if (mounted) setState(() => _failure = Api.errorMessage(error));
    } finally {
      if (mounted) setState(() => _saving = null);
    }
  }

  @override
  Widget build(BuildContext context) {
    final rows = _rows;
    return Column(
      mainAxisSize: MainAxisSize.min,
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: [
        if (rows == null && _failure == null) const LinearProgressIndicator(),
        if (_failure != null)
          Text(
            _failure!,
            style: TextStyle(color: Theme.of(context).colorScheme.error),
          ),
        if (rows != null && rows.isEmpty) const Text('아직 다이어리가 없어요.'),
        for (final row in rows ?? const <Map<String, dynamic>>[])
          CheckboxListTile(
            contentPadding: EdgeInsets.zero,
            dense: true,
            value: row[_field] == true,
            title: Text(row['title'] as String? ?? ''),
            secondary: _saving == row['book']
                ? const SizedBox.square(
                    dimension: 18,
                    child: CircularProgressIndicator(strokeWidth: 2),
                  )
                : null,
            onChanged: _saving != null
                ? null
                : (value) => _toggle(row, value ?? false),
          ),
      ],
    );
  }
}

/// Opens the choice of diaries shown on the radar ([radar]) or to friends.
Future<void> chooseSharedDiaries(BuildContext context, {required bool radar}) =>
    showStudioDialog<void>(
      context: context,
      builder: (dialog) => AlertDialog(
        title: Text(radar ? '레이더에 보여 줄 다이어리' : '친구에게 보여 줄 다이어리'),
        content: SizedBox(
          width: 340,
          child: SingleChildScrollView(
            child: Column(
              mainAxisSize: MainAxisSize.min,
              crossAxisAlignment: CrossAxisAlignment.stretch,
              children: [
                Text(
                  radar
                      ? '위치를 공유하는 동안 근처 수집가가 볼 수 있어요. 친구에게 보여 줄 다이어리와 따로 골라요.'
                      : '수락한 친구가 언제든 볼 수 있어요. 레이더에 보여 줄 다이어리와 따로 골라요.',
                  style: const TextStyle(fontSize: 13, height: 1.5),
                ),
                const SizedBox(height: 8),
                DiarySharingList(radar: radar),
              ],
            ),
          ),
        ),
        actions: [
          FilledButton(
            onPressed: () => Navigator.pop(dialog),
            child: const Text('완료'),
          ),
        ],
      ),
    );
