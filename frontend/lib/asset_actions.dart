import 'studio/study_session.dart';
import 'dart:typed_data';
import 'package:material_ui/material_ui.dart';
import 'api.dart';
import 'studio_dialog.dart';
import 'studio/book_board.dart';

Future<bool> confirmAssetDeletion(
  BuildContext context,
  Map<String, dynamic> asset, {
  bool permanent = false,
}) async {
  final typed = TextEditingController();
  bool busy = false;
  String? error;
  final accepted = await showStudioDialog<bool>(
    context: context,
    builder: (ctx) => StatefulBuilder(
      builder: (ctx, update) => AlertDialog(
        title: Text(permanent ? '영구 삭제할까요?' : '휴지통으로 보낼까요?'),
        content: SizedBox(
          width: 360,
          child: SingleChildScrollView(
            child: Column(
              mainAxisSize: MainAxisSize.min,
              crossAxisAlignment: CrossAxisAlignment.start,
              children: [
                Text(
                  permanent
                      ? '이 보물을 영구 삭제하면 복구할 수 없고, 붙여 둔 다이어리에서도 사진이 사라질 수 있어요.'
                      : '보물을 휴지통으로 옮겨요. 영구 삭제 전까지 복구할 수 있어요.',
                  style: const TextStyle(fontSize: 13, height: 1.6),
                ),
                const SizedBox(height: 18),
                Container(
                  width: double.infinity,
                  padding: const EdgeInsets.all(14),
                  decoration: BoxDecoration(
                    color: const Color(0xfffff6f4),
                    border: Border.all(color: const Color(0xffe7b4ad)),
                    borderRadius: BorderRadius.circular(8),
                  ),
                  child: Column(
                    crossAxisAlignment: CrossAxisAlignment.start,
                    children: [
                      const Text(
                        '삭제 확인',
                        style: TextStyle(
                          fontWeight: FontWeight.bold,
                          color: Color(0xff9d3e36),
                        ),
                      ),
                      const SizedBox(height: 10),
                      Text(
                        '아래 이름을 정확히 입력해 주세요.\n${asset['name']}',
                        style: const TextStyle(fontSize: 14, height: 1.7),
                      ),
                      const SizedBox(height: 12),
                      TextField(
                        controller: typed,
                        enabled: !busy,
                        autocorrect: false,
                        enableSuggestions: false,
                        onChanged: (_) => update(() => error = null),
                        decoration: InputDecoration(
                          labelText: '삭제할 에셋 이름',
                          hintText: asset['name'] as String,
                        ),
                      ),
                    ],
                  ),
                ),
                if (error != null)
                  Padding(
                    padding: const EdgeInsets.only(top: 10),
                    child: Text(
                      error!,
                      style: const TextStyle(color: Colors.red, fontSize: 12),
                    ),
                  ),
              ],
            ),
          ),
        ),
        actions: [
          TextButton(
            onPressed: busy ? null : () => Navigator.pop(ctx, false),
            child: const Text('취소'),
          ),
          FilledButton(
            style: FilledButton.styleFrom(
              backgroundColor: const Color(0xffa9453c),
            ),
            onPressed: busy || typed.text != asset['name']
                ? null
                : () async {
                    update(() => busy = true);
                    try {
                      final id = asset['id'];
                      await Api.post(
                        permanent
                            ? '/api/trash/$id/purge'
                            : '/api/assets/$id/trash',
                        {'name': typed.text},
                      );
                      if (permanent) NotebookImage.forgetAsset(id as String);
                      if (ctx.mounted) Navigator.pop(ctx, true);
                    } catch (e) {
                      if (ctx.mounted) {
                        update(() {
                          busy = false;
                          error = e.toString();
                        });
                      }
                    }
                  },
            child: Text(
              busy
                  ? '삭제 중…'
                  : permanent
                  ? '영구 삭제'
                  : '휴지통으로 이동',
            ),
          ),
        ],
      ),
    ),
  );
  typed.dispose();
  return accepted == true;
}

class AssetTrashDialog extends StatefulWidget {
  const AssetTrashDialog({super.key});
  @override
  State<AssetTrashDialog> createState() => _AssetTrashDialogState();
}

class _AssetTrashDialogState extends State<AssetTrashDialog> {
  List<Map<String, dynamic>> rows = [];
  bool loading = true;
  String? error;
  final restoring = <String>{};
  @override
  void initState() {
    super.initState();
    load();
  }

  Future<void> load() async {
    try {
      final result = List<Map<String, dynamic>>.from(
        await Api.get('/api/trash'),
      );
      if (mounted) {
        setState(() {
          rows = result;
          loading = false;
          error = null;
        });
      }
    } catch (e) {
      if (mounted) {
        setState(() {
          loading = false;
          error = e.toString();
        });
      }
    }
  }

  Future<void> restore(String id) async {
    StudySession.instance.action('trash_restore');
    setState(() => restoring.add(id));
    try {
      await Api.post('/api/trash/$id/restore');
      if (mounted) {
        setState(() {
          rows.removeWhere((a) => a['id'] == id);
          restoring.remove(id);
          error = null;
        });
      }
    } catch (e) {
      if (mounted) {
        setState(() {
          restoring.remove(id);
          error = e.toString();
        });
      }
    }
  }

  Future<void> purge(Map<String, dynamic> asset) async {
    StudySession.instance.action('trash_delete_permanently');
    if (!await confirmAssetDeletion(context, asset, permanent: true)) return;
    if (mounted) {
      setState(() => rows.removeWhere((row) => row['id'] == asset['id']));
    }
  }

  @override
  Widget build(BuildContext context) => AlertDialog(
    backgroundColor: const Color(0xfffffaf2),
    title: const Text('보물함 휴지통'),
    content: SizedBox(
      width: 380,
      height: 360,
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.start,
        children: [
          const Text(
            Api.demo
                ? '이 브라우저에 보관 중인 보물을 복구하거나 영구 삭제할 수 있어요.'
                : '휴지통에 넣은 보물은 7일이 지나면 자정에 자동으로 영구 삭제돼요.',
            style: TextStyle(fontSize: 13, height: 1.6),
          ),
          const SizedBox(height: 12),
          if (error != null)
            Text(
              error!,
              style: const TextStyle(color: Colors.red, fontSize: 12),
            ),
          Expanded(
            child: loading
                ? const Center(child: CircularProgressIndicator())
                : rows.isEmpty
                ? const Center(child: Text('휴지통이 비어 있어요.'))
                : ListView.separated(
                    itemCount: rows.length,
                    separatorBuilder: (_, i) => const Divider(),
                    itemBuilder: (_, i) {
                      final asset = rows[i];
                      final working = restoring.contains(asset['id']);
                      return Card(
                        color: Colors.white,
                        margin: const EdgeInsets.symmetric(vertical: 4),
                        child: Padding(
                          padding: const EdgeInsets.all(12),
                          child: Column(
                            crossAxisAlignment: CrossAxisAlignment.stretch,
                            children: [
                              Row(
                                children: [
                                  SizedBox(
                                    width: 48,
                                    height: 52,
                                    child: FutureBuilder<Uint8List>(
                                      future: Api.image(asset['thumbnail']),
                                      builder: (_, snapshot) => snapshot.hasData
                                          ? Image.memory(
                                              snapshot.data!,
                                              fit: BoxFit.contain,
                                            )
                                          : const Icon(Icons.image_outlined),
                                    ),
                                  ),
                                  const SizedBox(width: 12),
                                  Expanded(child: Text(asset['name'])),
                                ],
                              ),
                              Wrap(
                                alignment: WrapAlignment.end,
                                children: [
                                  TextButton(
                                    onPressed: working
                                        ? null
                                        : () => purge(asset),
                                    child: const Text(
                                      '영구 삭제',
                                      style: TextStyle(
                                        color: Color(0xffa9453c),
                                      ),
                                    ),
                                  ),
                                  OutlinedButton(
                                    onPressed: working
                                        ? null
                                        : () => restore(asset['id']),
                                    child: Text(working ? '복구 중…' : '복구'),
                                  ),
                                ],
                              ),
                            ],
                          ),
                        ),
                      );
                    },
                  ),
          ),
        ],
      ),
    ),
    actions: [
      TextButton(
        onPressed: () => Navigator.pop(context),
        child: const Tooltip(
          message: '닫기',
          child: Icon(Icons.close, semanticLabel: '닫기'),
        ),
      ),
    ],
  );
}
