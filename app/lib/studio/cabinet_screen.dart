import 'dart:math' as math;

import 'package:material_ui/material_ui.dart';

import '../api.dart';
import '../studio_dialog.dart';
import 'book_board.dart';
import 'notebook_model.dart';
import 'notebook_screen.dart';
import 'notebook_view_model.dart';
import 'studio_art.dart';

class CabinetScreen extends StatefulWidget {
  const CabinetScreen({
    super.key,
    required this.model,
    required this.wide,
    required this.connected,
    required this.assets,
    required this.onNotebook,
    required this.onAssets,
  });
  final NotebookViewModel model;
  final bool wide, connected;
  final List<Map<String, dynamic>> assets;
  final VoidCallback onNotebook, onAssets;

  @override
  State<CabinetScreen> createState() => _CabinetScreenState();
}

class _CabinetScreenState extends State<CabinetScreen> {
  bool unlocked = false;

  @override
  Widget build(BuildContext context) => ListenableBuilder(
    listenable: widget.model,
    builder: (context, _) {
      final model = widget.model;
      final doc = model.visible ?? NotebookDocument(cabinetPage, null);
      final style = doc.cabinetStyle;
      final name = style['name'] as String? ?? '내 사물함';
      final color = switch (style['color']) {
        'rose' => const Color(0xffd7aab1),
        'sky' => const Color(0xffa4c3d8),
        'cream' => const Color(0xffdbc59f),
        _ => const Color(0xffa7c7aa),
      };
      final scale = switch (style['size']) {
        'compact' => .74,
        'wide' => 1.0,
        _ => .91,
      };
      return StudioBookLayout(
        title: name.isEmpty ? '내 사물함' : name,
        subtitle: model.editing ? '스티커를 끌어 위치를 정하고 저장하세요.' : null,
        wide: widget.wide,
        board: LayoutBuilder(
          builder: (context, size) => Center(
            child: SizedBox(
              width: math.min(size.maxWidth * .91, 810) * scale,
              height: size.maxHeight * .86,
              child: SafeBody(
                interior: Center(
                  child: FilledButton.tonalIcon(
                    onPressed: unlocked ? widget.onNotebook : null,
                    icon: const Icon(Icons.auto_stories),
                    label: const Text('나의 수집 다이어리'),
                  ),
                ),
                door: TweenAnimationBuilder<double>(
                  duration: MediaQuery.disableAnimationsOf(context)
                      ? Duration.zero
                      : const Duration(milliseconds: 620),
                  tween: Tween(end: unlocked && !model.editing ? 1 : 0),
                  curve: Curves.easeInOut,
                  builder: (context, value, _) {
                    // The dial spins first, then the door swings open.
                    final spin = (value / .35).clamp(0.0, 1.0);
                    final swing = ((value - .35) / .65).clamp(0.0, 1.0);
                    return IgnorePointer(
                      ignoring: unlocked && !model.editing,
                      child: Transform(
                        alignment: Alignment.centerLeft,
                        transform: Matrix4.identity()
                          ..setEntry(3, 2, .001)
                          ..rotateY(-math.pi * .45 * swing),
                        child: SafeDoor(
                          color: color,
                          board: doc.items.isNotEmpty || model.editing
                              ? BookBoard(
                                  document: doc,
                                  model: model,
                                  cabinet: true,
                                )
                              : const SizedBox.shrink(),
                          dial: model.editing
                              ? null
                              : SafeDial(
                                  turn: spin,
                                  onTap: () => setState(() => unlocked = true),
                                ),
                        ),
                      ),
                    );
                  },
                ),
              ),
            ),
          ),
        ),
        footer: Column(
          crossAxisAlignment: CrossAxisAlignment.start,
          mainAxisSize: MainAxisSize.min,
          children: [
            if (model.busy) const LinearProgressIndicator(),
            if (model.error != null) Text(Api.errorMessage(model.error!)),
            if (model.selected != null && model.editing)
              OutlinedButton(
                onPressed: () => _adjust(context, model),
                child: const Text('크기'),
              ),
            Wrap(
              spacing: 8,
              runSpacing: 6,
              children: [
                if (model.editing) ...[
                  OutlinedButton(
                    onPressed: model.busy
                        ? null
                        : () => pickNotebookSticker(
                            context,
                            model,
                            widget.assets,
                          ),
                    child: const Text('스티커'),
                  ),
                  OutlinedButton(
                    onPressed: model.busy ? null : () => _style(context, style),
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
                ] else ...[
                  if (unlocked)
                    OutlinedButton(
                      onPressed: () => setState(() => unlocked = false),
                      child: const Text('금고 닫기'),
                    )
                  else
                    FilledButton(
                      onPressed: () => setState(() => unlocked = true),
                      child: const Text('금고 열기'),
                    ),
                  OutlinedButton(
                    onPressed:
                        !model.busy &&
                            widget.connected &&
                            model.document != null
                        ? model.edit
                        : null,
                    child: const Text('사물함 꾸미기'),
                  ),
                  TextButton(
                    onPressed: widget.onAssets,
                    child: const Text('에셋함'),
                  ),
                ],
              ],
            ),
          ],
        ),
      );
    },
  );

  Future<void> _adjust(BuildContext context, NotebookViewModel model) =>
      showStudioDialog<void>(
        context: context,
        builder: (dialog) => ListenableBuilder(
          listenable: model,
          builder: (_, _) {
            final item = model.selected;
            return AlertDialog(
              title: const Text('스티커 크기'),
              content: SizedBox(
                width: 300,
                child: Column(
                  mainAxisSize: MainAxisSize.min,
                  children: [
                    Slider(
                      value: (item?['size'] as num? ?? 23).toDouble().clamp(
                        10,
                        90,
                      ),
                      min: 10,
                      max: 90,
                      onChanged: (value) => model.patch({'size': value}),
                    ),
                  ],
                ),
              ),
              actions: [
                TextButton(
                  onPressed: () => Navigator.pop(dialog),
                  child: const Text('완료'),
                ),
              ],
            );
          },
        ),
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
          title: const Text('사물함 꾸미기'),
          content: SingleChildScrollView(
            child: Column(
              mainAxisSize: MainAxisSize.min,
              crossAxisAlignment: CrossAxisAlignment.start,
              children: [
                TextField(
                  controller: controller,
                  maxLength: 24,
                  decoration: const InputDecoration(labelText: '사물함 이름'),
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
                      'wide': '넓게',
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
