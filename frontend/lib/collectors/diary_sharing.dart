import 'package:material_ui/material_ui.dart';

import '../api.dart';
import '../studio_dialog.dart';
import 'collector_repository.dart';

/// Who may see a diary, chosen per diary like a social post.
const diaryVisibilities = {
  'private': '비공개',
  'friends': '친구에게만',
  'public': '전체 공개',
};

/// 비공개: only me. 친구에게만: accepted friends. 전체 공개: nearby
/// collectors on the radar, friends and 훔쳐보기.
const diaryVisibilityHelp =
    '비공개는 나만, 친구에게만은 수락한 친구만 봐요. 전체 공개는 친구, 근처 수집가(레이더), 훔쳐보기에서 누구나 볼 수 있어요.';

/// Each of my diaries with its visibility; changing one saves it at once.
/// Showing a diary shares it as it is now; later edits follow when its
/// pages are published.
class DiaryVisibilityList extends StatefulWidget {
  const DiaryVisibilityList({super.key});

  @override
  State<DiaryVisibilityList> createState() => _DiaryVisibilityListState();
}

class _DiaryVisibilityListState extends State<DiaryVisibilityList> {
  static const _repository = CollectorRepository();
  List<Map<String, dynamic>>? _rows;
  String? _failure, _saving;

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

  Future<void> _change(String book, String visibility) async {
    setState(() {
      _saving = book;
      _failure = null;
    });
    try {
      final rows = await _repository.share(book, visibility);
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
          Padding(
            padding: const EdgeInsets.symmetric(vertical: 4),
            child: Row(
              children: [
                Expanded(
                  child: Text(
                    row['title'] as String? ?? '',
                    maxLines: 1,
                    overflow: TextOverflow.ellipsis,
                  ),
                ),
                if (_saving == row['book'])
                  const Padding(
                    padding: EdgeInsets.only(right: 8),
                    child: SizedBox.square(
                      dimension: 16,
                      child: CircularProgressIndicator(strokeWidth: 2),
                    ),
                  ),
                DropdownButton<String>(
                  value: diaryVisibilities.containsKey(row['visibility'])
                      ? row['visibility'] as String
                      : 'private',
                  onChanged: _saving != null
                      ? null
                      : (value) {
                          if (value != null && value != row['visibility']) {
                            _change(row['book'] as String, value);
                          }
                        },
                  items: [
                    for (final entry in diaryVisibilities.entries)
                      DropdownMenuItem(
                        value: entry.key,
                        child: Text(entry.value),
                      ),
                  ],
                ),
              ],
            ),
          ),
      ],
    );
  }
}

/// Opens the visibility of each of my diaries.
Future<void> chooseDiaryVisibility(BuildContext context) =>
    showStudioDialog<void>(
      context: context,
      builder: (dialog) => AlertDialog(
        title: const Text('다이어리 공개 범위'),
        content: const SizedBox(
          width: 360,
          child: SingleChildScrollView(
            child: Column(
              mainAxisSize: MainAxisSize.min,
              crossAxisAlignment: CrossAxisAlignment.stretch,
              children: [
                Text(
                  diaryVisibilityHelp,
                  style: TextStyle(fontSize: 13, height: 1.5),
                ),
                SizedBox(height: 8),
                DiaryVisibilityList(),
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
