import 'package:material_ui/material_ui.dart';

import '../api.dart';
import '../studio_dialog.dart';
import 'asset_drawer.dart';
import 'notebook_model.dart';
import 'notebook_repository.dart';
import 'notebook_screen.dart';
import 'notebook_view_model.dart';
import 'safe_view.dart';

/// Home: the collector's safe. Turning the dial swings the 3D door open on
/// a two-shelf cabinet holding every diary; tapping the open door shuts it.
/// The door itself can be decorated with stickers and polaroids.
class CabinetScreen extends StatefulWidget {
  const CabinetScreen({
    super.key,
    required this.model,
    required this.books,
    required this.wide,
    required this.connected,
    required this.assets,
    required this.polaroids,
    required this.onOpenBook,
    required this.onNewBook,
    required this.onAssets,
  });
  final NotebookViewModel model;

  /// Diaries as `{id, title}`; '' is the first diary.
  final List<Map<String, dynamic>> books;
  final bool wide, connected;
  final List<Map<String, dynamic>> assets, polaroids;
  final ValueChanged<String> onOpenBook;
  final VoidCallback onNewBook, onAssets;

  @override
  State<CabinetScreen> createState() => _CabinetScreenState();
}

class _CabinetScreenState extends State<CabinetScreen> {
  bool unlocked = false;

  static Color doorColor(Object? name) => switch (name) {
    'rose' => const Color(0xffe3b4bc),
    'sky' => const Color(0xffa9cbe2),
    'cream' => const Color(0xffe8d3a8),
    _ => const Color(0xffa7d0ae),
  };

  void _add(Map<String, dynamic> asset) {
    final model = widget.model;
    if (model.busy || !widget.connected || model.document == null) return;
    if (!model.editing) {
      setState(() => unlocked = false);
      model.edit();
    }
    final photo = asset['kind'] == 'photo';
    if (!model.add(
      photo
          ? NotebookRepository.polaroid(asset)
          : NotebookRepository.sticker(asset),
      photo: photo,
    )) {
      ScaffoldMessenger.of(context).showSnackBar(
        SnackBar(
          content: Text(photo ? '금고에 사진을 더 붙일 수 없어요.' : '금고에 스티커를 더 붙일 수 없어요.'),
        ),
      );
    }
  }

  void _decorate() {
    final model = widget.model;
    if (model.busy || !widget.connected || model.document == null) return;
    setState(() => unlocked = false);
    model.edit();
  }

  @override
  Widget build(BuildContext context) => ListenableBuilder(
    listenable: widget.model,
    builder: (context, _) {
      final model = widget.model;
      final doc = model.visible ?? NotebookDocument(cabinetPage, null);
      final style = doc.cabinetStyle;
      final name = style['name'] as String? ?? '';
      final editing = model.editing;
      final drawer = NotebookAssetDrawer(
        stickers: widget.assets,
        polaroids: widget.polaroids,
        onAssets: widget.onAssets,
        horizontal: !widget.wide,
        onAdd: _add,
      );
      return StudioBookLayout(
        after: widget.wide && editing
            ? SizedBox(width: 236, child: drawer)
            : null,
        title: name.isEmpty ? '내 금고' : name,
        subtitle: editing
            ? '보물함에서 스티커나 폴라로이드를 골라 금고 문에 붙이고 끌어서 옮겨요.'
            : unlocked
            ? '다이어리를 눌러 꺼내요. 열린 문을 누르면 닫혀요.'
            : '다이얼을 돌려 금고를 열어요.',
        wide: widget.wide,
        board: Stack(
          children: [
            Positioned.fill(
              child: SafeView(
                open: unlocked && !editing,
                color: doorColor(style['color']),
                compact: style['size'] == 'compact',
                books: widget.books,
                onUnlock: editing
                    ? null
                    : () => setState(() => unlocked = true),
                onLock: editing ? null : () => setState(() => unlocked = false),
                onOpenBook: widget.onOpenBook,
                onNewBook: widget.connected ? widget.onNewBook : null,
                door: doc.items.isNotEmpty || doc.photos.isNotEmpty || editing
                    ? SafeDoorBoard(document: doc, model: model)
                    : null,
              ),
            ),
            if (!editing && widget.connected && model.document != null)
              Positioned(
                top: 0,
                right: 0,
                child: IconButton.filledTonal(
                  tooltip: '금고 꾸미기',
                  onPressed: model.busy ? null : _decorate,
                  icon: const Icon(Icons.auto_fix_high_outlined),
                ),
              ),
          ],
        ),
        footer: editing || model.busy || model.error != null
            ? Column(
                crossAxisAlignment: CrossAxisAlignment.start,
                mainAxisSize: MainAxisSize.min,
                children: [
                  if (model.busy) const LinearProgressIndicator(),
                  if (model.error != null) Text(Api.errorMessage(model.error!)),
                  if (!widget.wide && editing) drawer,
                  if (editing)
                    Wrap(
                      spacing: 8,
                      runSpacing: 6,
                      children: [
                        OutlinedButton(
                          onPressed: model.busy
                              ? null
                              : () => _style(context, style),
                          child: const Text('이름·색·크기'),
                        ),
                        TextButton(
                          onPressed: model.busy ? null : model.cancel,
                          child: const Text('취소'),
                        ),
                        FilledButton(
                          onPressed: model.busy ? null : model.publish,
                          child: const Text('저장'),
                        ),
                      ],
                    ),
                ],
              )
            : null,
      );
    },
  );

  Future<void> _style(BuildContext context, Map<String, dynamic> style) async {
    final controller = TextEditingController(
      text: style['name'] as String? ?? '',
    );
    var color = style['color'] as String? ?? 'mint';
    var size = style['size'] as String? ?? 'large';
    final model = widget.model;
    await showStudioDialog<void>(
      context: context,
      builder: (dialog) => StatefulBuilder(
        builder: (context, update) => AlertDialog(
          title: const Text('금고 꾸미기'),
          content: SingleChildScrollView(
            child: Column(
              mainAxisSize: MainAxisSize.min,
              crossAxisAlignment: CrossAxisAlignment.start,
              children: [
                TextField(
                  controller: controller,
                  maxLength: 24,
                  decoration: const InputDecoration(labelText: '금고 이름'),
                ),
                Wrap(
                  spacing: 6,
                  children: [
                    for (final item in const {
                      'mint': '민트',
                      'rose': '분홍',
                      'sky': '하늘',
                      'cream': '크림',
                    }.entries)
                      ChoiceChip(
                        avatar: CircleAvatar(
                          backgroundColor: doorColor(item.key),
                        ),
                        label: Text(item.value),
                        selected: color == item.key,
                        onSelected: (_) => update(() => color = item.key),
                      ),
                  ],
                ),
                Wrap(
                  spacing: 6,
                  children: [
                    for (final item in const {
                      'compact': '작게',
                      'large': '기본',
                      'wide': '크게',
                    }.entries)
                      ChoiceChip(
                        label: Text(item.value),
                        selected: size == item.key,
                        onSelected: (_) => update(() => size = item.key),
                      ),
                  ],
                ),
              ],
            ),
          ),
          actions: [
            TextButton(
              onPressed: () => Navigator.pop(dialog),
              child: const Text('취소'),
            ),
            FilledButton(
              onPressed: () {
                model.setCabinetStyle('name', controller.text.trim());
                model.setCabinetStyle('color', color);
                model.setCabinetStyle('size', size);
                Navigator.pop(dialog);
              },
              child: const Text('적용'),
            ),
          ],
        ),
      ),
    );
    await Future<void>.delayed(const Duration(milliseconds: 350));
    controller.dispose();
  }
}
