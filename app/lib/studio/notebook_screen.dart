import 'dart:math' as math;

import 'package:file_picker/file_picker.dart';
import 'package:material_ui/material_ui.dart';
import 'package:web/web.dart' as web;

import '../api.dart';
import '../studio_dialog.dart';
import 'asset_drawer.dart';
import 'book_board.dart';
import 'book_motion.dart';
import 'notebook_model.dart';
import 'notebook_repository.dart';
import 'notebook_view_model.dart';
import 'studio_shell.dart';

final _dropTarget = GlobalKey(debugLabel: 'notebook-drop-target');

class NotebookScreen extends StatelessWidget {
  const NotebookScreen({
    super.key,
    required this.model,
    required this.repository,
    required this.assets,
    required this.wide,
    required this.open,
    required this.onOpen,
    required this.onClose,
    required this.onBooks,
    required this.onAssets,
    this.polaroids = const [],
    this.onPolaroidCreated,
  });

  final NotebookViewModel model;
  final NotebookRepository repository;
  final List<Map<String, dynamic>> assets;

  /// Photo assets in the treasure box, placed as polaroids.
  final List<Map<String, dynamic>> polaroids;

  /// Told about a photo saved to the treasure box from the diary.
  final ValueChanged<Map<String, dynamic>>? onPolaroidCreated;
  final bool wide, open;
  final Future<bool> Function() onOpen;
  final VoidCallback onClose, onAssets, onBooks;

  /// Picks a photo, saves it to the treasure box as a polaroid and tapes it
  /// onto the page (entering edit mode when reading).
  Future<void> _addPhoto(BuildContext context) async {
    try {
      final picked = await FilePicker.platform.pickFiles(
        type: FileType.image,
        withData: true,
      );
      final file = picked?.files.single;
      final bytes = file?.bytes;
      if (file == null || bytes == null || !context.mounted) return;
      final asset = await repository.uploadPolaroid(bytes, file.name);
      onPolaroidCreated?.call(asset);
      if (context.mounted) _addTreasure(context, asset);
    } catch (error) {
      if (context.mounted) {
        ScaffoldMessenger.of(
          context,
        ).showSnackBar(SnackBar(content: Text(Api.errorMessage(error))));
      }
    }
  }

  /// Shows the link attached to a tapped sticker, or says there is none.
  void _showLink(BuildContext context, Map<String, dynamic> item, bool photo) {
    if (photo) return;
    final goods = item['goods'];
    final raw = item['url'] ?? (goods is Map ? goods['url'] : null);
    final uri = raw is String ? Uri.tryParse(raw) : null;
    final name =
        (item['name'] ?? (goods is Map ? goods['title'] : null) ?? '스티커')
            .toString();
    if (uri == null || !(uri.scheme == 'https' || uri.scheme == 'http')) {
      ScaffoldMessenger.of(
        context,
      ).showSnackBar(SnackBar(content: Text('$name에는 연결된 링크가 없어요.')));
      return;
    }
    showStudioDialog<void>(
      context: context,
      builder: (dialog) => AlertDialog(
        title: Text(name),
        content: Text(
          uri.host,
          style: const TextStyle(color: Color(0xff6d7684)),
        ),
        actions: [
          TextButton(
            onPressed: () => Navigator.pop(dialog),
            child: const Text('닫기'),
          ),
          FilledButton.icon(
            onPressed: () {
              web.window.open(uri.toString(), '_blank', 'noopener,noreferrer');
              Navigator.pop(dialog);
            },
            icon: const Icon(Icons.open_in_new, size: 18),
            label: const Text('링크 열기'),
          ),
        ],
      ),
    );
  }

  /// Sticks a sticker or tapes a polaroid on the page, entering edit mode
  /// first when reading. [at] is the drop point as a fraction of the board.
  void _addTreasure(
    BuildContext context,
    Map<String, dynamic> asset, {
    Offset? at,
  }) {
    if (!model.editing) model.edit();
    if (!model.editing) return;
    final photo = asset['kind'] == 'photo';
    if (!model.add(
      photo
          ? NotebookRepository.polaroid(asset)
          : NotebookRepository.sticker(asset),
      photo: photo,
    )) {
      ScaffoldMessenger.of(context).showSnackBar(
        SnackBar(
          content: Text(
            photo ? '이 장에 사진을 더 붙일 수 없어요.' : '이 장에 스티커를 더 붙일 수 없어요.',
          ),
        ),
      );
      return;
    }
    if (at != null) {
      final size = (model.selected?['size'] as num? ?? (photo ? 35 : 23))
          .toDouble();
      model.patch({
        'x': (at.dx * 100 - size / 2).clamp(0, 100 - size),
        'y': (at.dy * 100 - size / 2).clamp(0, 100 - size),
      });
    }
  }

  Future<void> _renameCover(BuildContext context) async {
    final controller = TextEditingController(text: model.coverTitle);
    try {
      final title = await showStudioDialog<String>(
        context: context,
        builder: (dialog) => AlertDialog(
          title: const Text('다이어리 이름'),
          content: TextField(
            controller: controller,
            maxLength: 24,
            autofocus: true,
          ),
          actions: [
            TextButton(
              onPressed: () => Navigator.pop(dialog),
              child: const Text('취소'),
            ),
            FilledButton(
              onPressed: () => Navigator.pop(dialog, controller.text.trim()),
              child: const Text('저장'),
            ),
          ],
        ),
      );
      if (title != null && context.mounted) await model.renameCover(title);
    } catch (failure) {
      if (context.mounted) {
        ScaffoldMessenger.of(
          context,
        ).showSnackBar(SnackBar(content: Text(Api.errorMessage(failure))));
      }
    } finally {
      controller.dispose();
    }
  }

  @override
  Widget build(BuildContext context) => ListenableBuilder(
    listenable: model,
    builder: (context, _) {
      final doc = model.visible ?? NotebookDocument(firstNotebookPage, null);
      final editing = model.editing;
      final drawerOpen = editing || (open && model.document != null);
      final atLastPage =
          model.document != null &&
          model.pages.isNotEmpty &&
          model.document!.key == model.pages.last;
      final page = editing
          ? BookBoard(document: doc, model: model)
          : BookMotion(
              document: doc,
              title: model.coverTitle,
              open: open,
              onOpen: onOpen,
              appendsPage: atLastPage,
              onItemTap: (item, photo) => _showLink(context, item, photo),
              onTurn: model.turn,
              canTurn: (direction) {
                final index = model.pages.indexOf(model.document?.key ?? '');
                return !model.busy &&
                    index >= 0 &&
                    index + direction >= 0 &&
                    (direction > 0 || index + direction < model.pages.length);
              },
            );
      // Stickers can be dropped straight onto the page from the drawer.
      final book = drawerOpen
          ? DragTarget<Map<String, dynamic>>(
              onWillAcceptWithDetails: (_) => !model.busy,
              onAcceptWithDetails: (details) {
                final target = _dropTarget.currentContext?.findRenderObject();
                if (target is! RenderBox || !target.hasSize) {
                  _addTreasure(context, details.data);
                  return;
                }
                final local = target.globalToLocal(details.offset);
                _addTreasure(
                  context,
                  details.data,
                  at: Offset(
                    local.dx / target.size.width,
                    local.dy / target.size.height,
                  ),
                );
              },
              builder: (_, hovering, _) => KeyedSubtree(
                key: _dropTarget,
                child: DecoratedBox(
                  position: DecorationPosition.foreground,
                  decoration: BoxDecoration(
                    borderRadius: BorderRadius.circular(14),
                    border: hovering.isEmpty
                        ? null
                        : Border.all(color: const Color(0xff337668), width: 3),
                  ),
                  child: page,
                ),
              ),
            )
          : page;
      final drawer = NotebookAssetDrawer(
        stickers: assets,
        polaroids: polaroids,
        onNewPolaroid: model.busy ? null : () => _addPhoto(context),
        onAssets: onAssets,
        onAdd: (asset) => _addTreasure(context, asset),
        header: editing ? _PhotoMemo(model: model) : null,
      );
      final selection = _SelectionTools(model: model);
      final pagePicker = _PagePicker(model: model);
      return StudioBookLayout(
        title: editing
            ? '다이어리 편집'
            : open
            ? '내 다이어리'
            : '다이어리 표지',
        subtitle: open && !editing ? '오른쪽 모서리를 왼쪽으로 끌어 장을 넘겨요.' : null,
        wide: wide,
        board: book,
        before: drawerOpen && wide
            ? SizedBox(width: 145, child: pagePicker)
            : null,
        after: drawerOpen && wide ? SizedBox(width: 236, child: drawer) : null,
        footer: Column(
          crossAxisAlignment: CrossAxisAlignment.stretch,
          mainAxisSize: MainAxisSize.min,
          children: [
            if (model.busy) const LinearProgressIndicator(),
            if (model.error != null)
              Padding(
                padding: const EdgeInsets.only(bottom: 6),
                child: Text(
                  Api.errorMessage(model.error!),
                  style: TextStyle(color: Theme.of(context).colorScheme.error),
                ),
              ),
            if (!wide && drawerOpen)
              Padding(
                padding: const EdgeInsets.only(bottom: 6),
                child: NotebookAssetDrawer(
                  stickers: assets,
                  polaroids: polaroids,
                  onNewPolaroid: model.busy ? null : () => _addPhoto(context),
                  onAssets: onAssets,
                  onAdd: (asset) => _addTreasure(context, asset),
                  horizontal: true,
                ),
              ),
            if (editing) ...[
              Wrap(
                spacing: 8,
                runSpacing: 5,
                children: [
                  OutlinedButton(
                    onPressed: model.busy ? null : () => _paper(context, model),
                    child: const Text('속지'),
                  ),
                  if (model.selected != null && model.photoSelected)
                    OutlinedButton(
                      onPressed: model.busy
                          ? null
                          : () => _tape(context, model),
                      child: const Text('테이프'),
                    ),
                ],
              ),
              if (!wide && model.selected != null && model.photoSelected)
                TextButton.icon(
                  onPressed: model.busy
                      ? null
                      : () => showStudioDialog<void>(
                          context: context,
                          builder: (_) => AlertDialog(
                            title: const Text('선택한 항목'),
                            content: SizedBox(width: 330, child: selection),
                          ),
                        ),
                  icon: const Icon(Icons.tune),
                  label: const Text('메모'),
                ),
              Wrap(
                spacing: 8,
                children: [
                  TextButton(
                    onPressed: model.busy ? null : model.cancel,
                    child: const Text('취소'),
                  ),
                  FilledButton(
                    onPressed: model.busy ? null : model.publish,
                    child: const Text('게시'),
                  ),
                ],
              ),
            ] else if (open) ...[
              Text(
                doc.pageLabel,
                style: const TextStyle(fontWeight: FontWeight.w700),
              ),
              Wrap(
                spacing: 8,
                runSpacing: 5,
                children: [
                  TextButton(
                    onPressed: model.busy ? null : onClose,
                    child: const Text('표지 닫기'),
                  ),
                  if (!wide)
                    OutlinedButton(
                      onPressed: model.busy
                          ? null
                          : () => showStudioDialog<void>(
                              context: context,
                              builder: (_) => AlertDialog(
                                title: const Text('장 선택'),
                                content: SizedBox(
                                  width: 320,
                                  child: pagePicker,
                                ),
                              ),
                            ),
                      child: const Text('장 선택'),
                    ),
                  FilledButton(
                    onPressed: model.busy ? null : model.edit,
                    child: const Text('편집'),
                  ),
                ],
              ),
            ] else ...[
              TextButton.icon(
                onPressed: onBooks,
                icon: const Icon(Icons.library_books_outlined),
                label: const Text('다이어리 목록'),
              ),
              TextButton(
                onPressed: () => _renameCover(context),
                child: const Text('다이어리 이름 바꾸기'),
              ),
              Text(
                model.document == null
                    ? '표지를 열어 첫 장을 보세요.'
                    : '최근에 보던 장 · ${doc.pageLabel}',
              ),
            ],
          ],
        ),
      );
    },
  );
}

class StudioBookLayout extends StatelessWidget {
  const StudioBookLayout({
    super.key,
    required this.title,
    required this.wide,
    required this.board,
    required this.footer,
    this.subtitle,
    this.before,
    this.after,
  });

  final String title;
  final String? subtitle;
  final bool wide;
  final Widget board, footer;
  final Widget? before, after;

  @override
  Widget build(BuildContext context) => LayoutBuilder(
    builder: (context, constraints) => SingleChildScrollView(
      child: SizedBox(
        width: constraints.maxWidth,
        height: math.max(constraints.maxHeight, wide ? 505 : 570),
        child: Padding(
          padding: EdgeInsets.all(wide ? 22 : 12),
          child: Column(
            crossAxisAlignment: CrossAxisAlignment.stretch,
            children: [
              Text(
                title,
                style: Theme.of(context).textTheme.headlineSmall?.copyWith(
                  fontWeight: FontWeight.w700,
                ),
              ),
              if (subtitle != null)
                Padding(
                  padding: const EdgeInsets.only(top: 3),
                  child: Text(
                    subtitle!,
                    style: const TextStyle(color: Color(0xff59697a)),
                  ),
                ),
              const SizedBox(height: 12),
              Expanded(
                child: Row(
                  crossAxisAlignment: CrossAxisAlignment.stretch,
                  children: [
                    if (before != null) ...[before!, const SizedBox(width: 12)],
                    Expanded(child: board),
                    if (after != null) ...[const SizedBox(width: 12), after!],
                  ],
                ),
              ),
              const SizedBox(height: 12),
              StudioPanel(child: footer),
            ],
          ),
        ),
      ),
    ),
  );
}

class StudioPanel extends StatelessWidget {
  const StudioPanel({super.key, required this.child});
  final Widget child;

  @override
  Widget build(BuildContext context) => Container(
    padding: const EdgeInsets.all(12),
    decoration: BoxDecoration(
      color: Colors.white,
      border: Border.all(color: studioLine),
      borderRadius: BorderRadius.circular(13),
    ),
    child: child,
  );
}

class _PagePicker extends StatelessWidget {
  const _PagePicker({required this.model});
  final NotebookViewModel model;

  /// Leaves the current edit (saving or discarding changes after asking)
  /// and then runs [action]. Returns early if the user cancels.
  Future<void> _leaveEditThen(
    BuildContext context,
    Future<void> Function() action,
  ) async {
    if (ModalRoute.of(context) is RawDialogRoute) Navigator.pop(context);
    if (model.editing) {
      if (model.dirty) {
        final choice = await showStudioDialog<String>(
          context: context,
          builder: (dialog) => AlertDialog(
            title: const Text('저장하지 않은 변경이 있어요'),
            content: const Text('이 장을 게시하고 이동할까요, 변경을 버리고 이동할까요?'),
            actions: [
              TextButton(
                onPressed: () => Navigator.pop(dialog),
                child: const Text('취소'),
              ),
              TextButton(
                onPressed: () => Navigator.pop(dialog, 'discard'),
                child: const Text('버리고 이동'),
              ),
              FilledButton(
                onPressed: () => Navigator.pop(dialog, 'publish'),
                child: const Text('게시하고 이동'),
              ),
            ],
          ),
        );
        if (choice == null) return;
        if (choice == 'publish') {
          if (!await model.publish()) return;
        } else {
          model.cancel();
        }
      } else {
        model.cancel();
      }
    }
    await action();
  }

  @override
  Widget build(BuildContext context) => StudioPanel(
    child: SingleChildScrollView(
      child: Column(
        mainAxisSize: MainAxisSize.min,
        crossAxisAlignment: CrossAxisAlignment.stretch,
        children: [
          for (final key in model.pages)
            key == model.visible?.key
                ? FilledButton.tonal(
                    onPressed: null,
                    child: Text(NotebookDocument(key, null).pageLabel),
                  )
                : TextButton(
                    onPressed: model.busy
                        ? null
                        : () => _leaveEditThen(context, () async {
                            await model.open(key);
                          }),
                    child: Text(NotebookDocument(key, null).pageLabel),
                  ),
          const SizedBox(height: 4),
          OutlinedButton.icon(
            onPressed: model.busy
                ? null
                : () => _leaveEditThen(context, () async {
                    await model.newPage();
                  }),
            icon: const Icon(Icons.add, size: 18),
            label: const Text('새 장'),
          ),
        ],
      ),
    ),
  );
}

/// Memo field for a selected polaroid, shown at the top of the drawer.
class _PhotoMemo extends StatelessWidget {
  const _PhotoMemo({required this.model});
  final NotebookViewModel model;

  @override
  Widget build(BuildContext context) {
    final row = model.selected;
    if (row == null || !model.photoSelected) return const SizedBox.shrink();
    return TextFormField(
      key: ValueKey(row['id'] ?? model.selection),
      initialValue: row['caption'] as String? ?? '',
      maxLength: 70,
      decoration: const InputDecoration(labelText: '폴라로이드 메모', isDense: true),
      onChanged: (value) => model.patch({'caption': value}),
    );
  }
}

class _SelectionTools extends StatelessWidget {
  const _SelectionTools({required this.model});
  final NotebookViewModel model;

  @override
  Widget build(BuildContext context) => ListenableBuilder(
    listenable: model,
    builder: (context, _) {
      final row = model.selected;
      return StudioPanel(
        child: SingleChildScrollView(
          child: Column(
            crossAxisAlignment: CrossAxisAlignment.stretch,
            mainAxisSize: MainAxisSize.min,
            children: [
              Text(
                row == null ? '붙인 항목을 선택해 주세요' : '선택한 항목',
                style: const TextStyle(fontWeight: FontWeight.w700),
              ),
              if (row != null) ...[
                const SizedBox(height: 8),
                if (model.photoSelected)
                  TextFormField(
                    key: ValueKey(row['id'] ?? model.selection),
                    initialValue: row['caption'] as String? ?? '',
                    maxLength: 70,
                    decoration: const InputDecoration(labelText: '폴라로이드 메모'),
                    onChanged: (value) => model.patch({'caption': value}),
                  ),
                const Text(
                  '회전·크기·떼기는 붙인 항목 옆 버튼으로 해요.',
                  style: TextStyle(fontSize: 12),
                ),
              ],
            ],
          ),
        ),
      );
    },
  );
}

Future<void> pickNotebookSticker(
  BuildContext context,
  NotebookViewModel model,
  List<Map<String, dynamic>> assets,
) async {
  final item = await showStudioDialog<Map<String, dynamic>>(
    context: context,
    builder: (dialog) => AlertDialog(
      title: const Text('붙일 스티커'),
      content: SizedBox(
        width: 390,
        height: 320,
        child: assets.isEmpty
            ? const Center(child: Text('내 보물함에서 스티커를 먼저 만들어 주세요.'))
            : ListView.builder(
                itemCount: assets.length,
                itemBuilder: (_, i) {
                  final asset = assets[i];
                  return ListTile(
                    leading: SizedBox.square(
                      dimension: 50,
                      child: NotebookImage(ref: {'__gmAsset': asset['id']}),
                    ),
                    title: Text(asset['name']),
                    onTap: () => Navigator.pop(dialog, asset),
                  );
                },
              ),
      ),
    ),
  );
  if (item != null &&
      context.mounted &&
      !model.add(NotebookRepository.sticker(item))) {
    ScaffoldMessenger.of(
      context,
    ).showSnackBar(const SnackBar(content: Text('이 화면에 스티커를 더 붙일 수 없어요.')));
  }
}

Future<void> _paper(BuildContext context, NotebookViewModel model) =>
    showStudioDialog<void>(
      context: context,
      builder: (dialog) => ListenableBuilder(
        listenable: model,
        builder: (context, _) {
          final style = model.visible?.data['paperStyle'] as Map? ?? {};
          return AlertDialog(
            title: const Text('속지'),
            content: SizedBox(
              width: 340,
              child: Column(
                mainAxisSize: MainAxisSize.min,
                crossAxisAlignment: CrossAxisAlignment.start,
                children: [
                  const Text('색'),
                  Wrap(
                    spacing: 6,
                    children: [
                      for (final option in const {
                        'cream': '크림',
                        'sky': '하늘',
                        'mint': '민트',
                        'rose': '분홍',
                      }.entries)
                        ChoiceChip(
                          label: Text(option.value),
                          selected: (style['color'] ?? 'cream') == option.key,
                          onSelected: (_) =>
                              model.setPaperStyle('color', option.key),
                        ),
                    ],
                  ),
                  const SizedBox(height: 8),
                  const Text('무늬'),
                  Wrap(
                    spacing: 6,
                    children: [
                      for (final option in const {
                        'scrap': '다꾸',
                        'lined': '줄노트',
                        'blank': '무지',
                        'grid': '모눈',
                        'dot': '도트',
                      }.entries)
                        ChoiceChip(
                          label: Text(option.value),
                          selected: (style['pattern'] ?? 'scrap') == option.key,
                          onSelected: (_) =>
                              model.setPaperStyle('pattern', option.key),
                        ),
                    ],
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

Future<void> _tape(BuildContext context, NotebookViewModel model) =>
    showStudioDialog<void>(
      context: context,
      builder: (dialog) => SimpleDialog(
        title: const Text('테이프'),
        children: [
          for (final option in const {
            'kraft': '크라프트',
            'mint': '민트',
            'rose': '분홍',
            'none': '없음',
          }.entries)
            SimpleDialogOption(
              child: Text(option.value),
              onPressed: () {
                model.patch({'tape': option.key});
                Navigator.pop(dialog);
              },
            ),
        ],
      ),
    );
