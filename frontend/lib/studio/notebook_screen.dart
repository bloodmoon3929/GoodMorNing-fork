import 'dart:math' as math;

import 'package:file_picker/file_picker.dart';
import 'package:flutter/services.dart';
import 'package:material_ui/material_ui.dart';

import '../api.dart';
import '../studio_dialog.dart';
import 'asset_drawer.dart';
import 'book_board.dart';
import 'book_motion.dart';
import 'diary_shelf.dart';
import 'notebook_model.dart';
import 'notebook_repository.dart';
import 'notebook_view_model.dart';
import 'page_guide.dart';
import 'sticker_memo.dart';
import 'studio_shell.dart';
import 'studio_art.dart';
import 'study_session.dart';

class NotebookScreen extends StatefulWidget {
  const NotebookScreen({
    super.key,
    required this.model,
    required this.repository,
    required this.assets,
    required this.wide,
    required this.open,
    required this.onOpen,
    required this.onClose,
    required this.books,
    required this.onSelectBook,
    required this.onTitleChanged,
    required this.onNewBook,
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
  final VoidCallback onClose, onAssets, onNewBook;
  final List<Map<String, dynamic>> books;
  final ValueChanged<String> onSelectBook;
  final void Function(String id, String title) onTitleChanged;

  @override
  State<NotebookScreen> createState() => _NotebookScreenState();
}

class _NotebookScreenState extends State<NotebookScreen> {
  final _bookKey = GlobalKey();
  Future<bool>? _openingPermission;
  bool _loadingCover = false;
  bool _mobileDrawerOpen = false;
  bool _mobileDragging = false;

  /// Shows only the diary after something is stuck on it.
  bool _focus = false;

  /// The last page whose back cover is showing (turned past the end).
  String? _backCoverOf;

  void _setFocus(bool value) {
    if (_focus != value) setState(() => _focus = value);
  }

  void _toggleMobileDrawer() {
    if (!_mobileDrawerOpen) StudySession.instance.action('drawer_open');
    setState(() {
      _mobileDrawerOpen = !_mobileDrawerOpen;
      _mobileDragging = false;
    });
  }

  Future<void> _openCover() async {
    if (_loadingCover || model.busy) return;
    _loadingCover = true;
    _openingPermission = requestBookOrientation();
    try {
      if (await widget.onOpen()) {
        StudySession.instance.action('diary_open');
      } else {
        _openingPermission = null;
      }
    } finally {
      _loadingCover = false;
    }
  }

  /// The diary whose first page was already read ahead from the shelf.
  String? _warmedBook;

  /// While the shelf shows, read the page the cover opens on (and its
  /// pictures) so opening it does not wait on the network.
  void _warmUp() {
    final book = repository.bookId;
    if (_warmedBook == book || model.busy) return;
    _warmedBook = book;
    model.prefetch().then((page) {
      if (book == repository.bookId) NotebookImage.warm(page);
    });
  }

  void _closeCover() {
    _openingPermission = null;
    _focus = false;
    _backCoverOf = null;
    if (_mobileDrawerOpen) _toggleMobileDrawer();
    widget.onClose();
  }

  Future<void> _returnToShelf(BuildContext context) =>
      _leaveDiaryEdit(context, model, () async {
        StudySession.instance.action('diary_list');
        _closeCover();
      });

  NotebookViewModel get model => widget.model;
  NotebookRepository get repository => widget.repository;

  /// Picks a photo, saves it to the treasure box as a polaroid and tapes it
  /// onto the page (entering edit mode when reading).
  Future<void> _addPhoto(BuildContext context) async {
    StudySession.instance.action('polaroid_import');
    try {
      final picked = await FilePicker.platform.pickFiles(
        type: FileType.image,
        withData: true,
      );
      final file = picked?.files.single;
      final bytes = file?.bytes;
      if (file == null || bytes == null || !context.mounted) return;
      final asset = await repository.uploadPolaroid(bytes, file.name);
      widget.onPolaroidCreated?.call(asset);
      if (context.mounted) _addTreasure(context, asset);
    } catch (error) {
      if (context.mounted) {
        ScaffoldMessenger.of(
          context,
        ).showSnackBar(SnackBar(content: Text(Api.errorMessage(error))));
      }
    }
  }

  /// Sticks a sticker or tapes a polaroid on the page, entering edit mode
  /// first when reading. [at] is the drop point as a fraction of the board.
  void _addTreasure(
    BuildContext context,
    Map<String, dynamic> asset, {
    ({Offset point, Size page})? drop,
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
    if (drop != null) {
      final selected = model.selected!;
      final ratio = (selected['size'] as num).toDouble() / 100;
      final angle = (selected['rotation'] as num).toDouble() * math.pi / 180;
      final dimensions = notebookPlacementSize(
        page: drop.page,
        fraction: ratio,
        rotationReach: math.cos(angle).abs() + math.sin(angle).abs(),
        photo: photo,
      );
      model.patch({
        'x': (100 * (drop.point.dx - dimensions.width / 2) / drop.page.width)
            .clamp(0, 100),
        'y': (100 * (drop.point.dy - dimensions.height / 2) / drop.page.height)
            .clamp(0, 100),
      });
    }
    if (_mobileDrawerOpen) _toggleMobileDrawer();
    // Show the whole diary so a new sticker can be seen in place; a polaroid
    // keeps the layout so its memo can be written right away.
    if (!photo) _setFocus(true);
  }

  Widget _droppablePage(Widget page) => Builder(
    builder: (context) => DragTarget<Map<String, dynamic>>(
      onWillAcceptWithDetails: (_) => !model.busy,
      onAcceptWithDetails: (details) {
        final target = context.findRenderObject();
        if (target is! RenderBox || !target.hasSize || target.size.isEmpty) {
          return;
        }
        _addTreasure(
          context,
          details.data,
          drop: (
            point: target.globalToLocal(details.offset),
            page: target.size,
          ),
        );
      },
      builder: (_, hovering, _) => DecoratedBox(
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
  );

  Future<void> _renameCover(BuildContext context) async {
    final bookId = repository.bookId;
    var draft = model.coverTitle;
    var design = model.coverDesign;
    try {
      final title = await showStudioDialog<String>(
        context: context,
        builder: (dialog) => AlertDialog(
          title: const Text('다이어리 표지'),
          content: StatefulBuilder(
            builder: (context, update) => Column(
              mainAxisSize: MainAxisSize.min,
              crossAxisAlignment: CrossAxisAlignment.start,
              children: [
                TextFormField(
                  initialValue: draft,
                  decoration: const InputDecoration(labelText: '표지 이름'),
                  maxLength: 24,
                  autofocus: true,
                  onChanged: (value) => draft = value,
                ),
                const SizedBox(height: 8),
                const Text('표지 디자인'),
                const SizedBox(height: 8),
                Wrap(
                  spacing: 6,
                  runSpacing: 6,
                  children: [
                    for (final entry in coverPalettes.entries)
                      ChoiceChip(
                        avatar: CircleAvatar(backgroundColor: entry.value.base),
                        label: Text(entry.value.label),
                        selected: design == entry.key,
                        onSelected: (_) => update(() => design = entry.key),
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
              onPressed: () => Navigator.pop(dialog, draft.trim()),
              child: const Text('저장'),
            ),
          ],
        ),
      );
      if (title == null || !context.mounted || bookId != repository.bookId) {
        return;
      }
      await model.saveCover(title, design);
      if (context.mounted && bookId == repository.bookId) {
        widget.onTitleChanged(bookId, model.coverTitle);
      }
    } catch (failure) {
      if (context.mounted) {
        final message = Api.errorMessage(failure);
        ScaffoldMessenger.of(context).showSnackBar(
          SnackBar(
            content: Text(
              message.contains('페이지')
                  ? '공유 서버가 아직 다이어리 이름 저장을 지원하지 않아요. 서버를 최신 버전으로 다시 시작해야 해요.'
                  : message,
            ),
          ),
        );
      }
    }
  }

  @override
  Widget build(BuildContext context) => ListenableBuilder(
    listenable: model,
    builder: (context, _) {
      final doc = model.visible ?? NotebookDocument(firstNotebookPage, null);
      final editing = model.editing;
      final pageIndex = model.pages.indexOf(model.document?.key ?? '');
      StudySession.instance.showPage(
        widget.open && pageIndex >= 0 ? pageIndex + 1 : null,
        pageCount: model.pages.length,
        editing: editing,
      );
      final drawerOpen = editing || (widget.open && model.document != null);
      if (widget.open) {
        // Pictures on the neighbouring pages load before the page turns.
        NotebookImage.warm(model.neighbour(1));
        NotebookImage.warm(model.neighbour(-1));
      } else {
        WidgetsBinding.instance.addPostFrameCallback((_) {
          if (mounted && !widget.open) _warmUp();
        });
      }
      final atLastPage =
          model.document != null &&
          model.pages.isNotEmpty &&
          model.document!.key == model.pages.last;
      final page = BookMotion(
        key: _bookKey,
        onRename: model.busy ? null : () => _renameCover(context),
        document: doc,
        previous: model.neighbour(-1),
        next: model.neighbour(1),
        before: model.neighbour(-2),
        title: model.coverTitle,
        coverDesign: model.coverDesign,
        open: widget.open,
        onOpen: widget.onOpen,
        onClose: model.busy ? null : _closeCover,
        openingPermission: _openingPermission,
        atFirstPage: model.atFirstPage || model.document == null,
        appendsPage: atLastPage,
        onItemLongPress: (item, photo, at) {
          if (!photo) showStickerMemo(context, item, at);
        },
        onTurn: (direction) async {
          // Turning past the last page closes the book on its back cover.
          if (direction > 0 && atLastPage && !editing) {
            setState(() => _backCoverOf = model.document!.key);
            return true;
          }
          return model.turn(direction);
        },
        canTurn: (direction) {
          final index = model.pages.indexOf(model.document?.key ?? '');
          return !model.busy &&
              index >= 0 &&
              index + direction >= 0 &&
              (direction > 0 || index + direction < model.pages.length);
        },
        editor: editing ? BookBoard(document: doc, model: model) : null,
        decorateCurrentPage: drawerOpen ? _droppablePage : null,
        overlay: editing
            ? _EditTools(
                model: model,
                wide: widget.wide,
                onAddPhoto: () => _addPhoto(context),
              )
            : widget.open && model.document != null
            ? _EditTab(
                onEdit: model.busy ? null : model.edit,
                onAddPhoto: model.busy ? null : () => _addPhoto(context),
              )
            : null,
      );
      final showBackCover =
          widget.open &&
          !editing &&
          atLastPage &&
          _backCoverOf == model.document?.key;
      final backCover = GestureDetector(
        behavior: HitTestBehavior.opaque,
        onHorizontalDragEnd: (details) {
          if ((details.primaryVelocity ?? 0) > 120) {
            setState(() => _backCoverOf = null);
          }
        },
        child: LayoutBuilder(
          builder: (context, box) {
            final height = math.min(box.maxHeight - 16, box.maxWidth / .64);
            return Center(
              child: SizedBox(
                height: height,
                width: height * .64,
                child: DiaryBackCover(
                  title: model.coverTitle,
                  design: model.coverDesign,
                  onBack: () => setState(() => _backCoverOf = null),
                  onAddPage: model.busy
                      ? null
                      : () async {
                          setState(() => _backCoverOf = null);
                          await model.turn(1);
                        },
                ),
              ),
            );
          },
        ),
      );
      final drawer = NotebookAssetDrawer(
        stickers: widget.assets,
        polaroids: widget.polaroids,
        onNewPolaroid: model.busy ? null : () => _addPhoto(context),
        onAssets: widget.onAssets,
        onAdd: (asset) => _addTreasure(context, asset),
        header: editing && widget.wide ? _PhotoMemo(model: model) : null,
        horizontal: !widget.wide,
        dragOnHold: !widget.wide,
        onDragActiveChanged: (active) {
          if (_mobileDrawerOpen) setState(() => _mobileDragging = active);
        },
      );
      final pagePicker = _PagePicker(model: model, notebookContext: context);
      final layout = StudioBookLayout(
        title: !widget.open
            ? '내 다이어리'
            : editing
            ? '${model.coverTitle} · 편집'
            : model.coverTitle,
        subtitle: widget.open && !editing
            ? widget.wide
                  ? '모서리를 끌어 장을 넘겨요.'
                  : '책 위를 좌우로 밀어 장을 넘겨요.'
            : !widget.open
            ? '좌우로 책을 고르고 가운데 표지를 눌러 펼쳐요.'
            : null,
        wide: widget.wide,
        headerAction: widget.open
            ? Row(
                mainAxisSize: MainAxisSize.min,
                children: [
                  GuideTarget(
                    id: 'diary.focus',
                    child: IconButton(
                      tooltip: '다이어리만 보기',
                      visualDensity: VisualDensity.compact,
                      onPressed: () => _setFocus(true),
                      icon: const Icon(Icons.fullscreen),
                    ),
                  ),
                  TextButton(
                    onPressed: model.busy
                        ? null
                        : () => _returnToShelf(context),
                    style: TextButton.styleFrom(
                      minimumSize: const Size(0, 34),
                      padding: const EdgeInsets.symmetric(horizontal: 6),
                      tapTargetSize: MaterialTapTargetSize.shrinkWrap,
                    ),
                    child: const Text('다이어리 목록'),
                  ),
                ],
              )
            : null,
        focus: _focus && widget.open,
        onExitFocus: () => _setFocus(false),
        board: showBackCover
            ? backCover
            : widget.open
            ? GuideTarget(id: 'diary.book', child: page)
            : GuideTarget(
                id: 'diary.shelf',
                child: DiaryShelf(
                  key: ValueKey(widget.wide),
                  viewportFraction: widget.wide ? .39 : .64,
                  books: widget.books,
                  selectedId: repository.bookId,
                  selectedCover: InkWell(
                    excludeFromSemantics: true,
                    onTap: model.busy ? null : _openCover,
                    child: DiaryCover(
                      title: model.coverTitle,
                      design: model.coverDesign,
                      onOpen: model.busy ? null : _openCover,
                      onTitleTap: model.busy
                          ? null
                          : () => _renameCover(context),
                    ),
                  ),
                  onSelect: widget.onSelectBook,
                  onNew: widget.onNewBook,
                ),
              ),
        before: drawerOpen && widget.wide
            ? SizedBox(width: 145, child: pagePicker)
            : null,
        after: drawerOpen && widget.wide
            ? SizedBox(
                width: 236,
                child: GuideTarget(id: 'diary.drawer', child: drawer),
              )
            : null,
        footerLabel: !widget.wide && drawerOpen ? '보물함' : null,
        onFooterPressed: !widget.wide ? _toggleMobileDrawer : null,
        footer: !widget.open && !model.busy && model.error == null
            ? null
            : Column(
                crossAxisAlignment: CrossAxisAlignment.stretch,
                mainAxisSize: MainAxisSize.min,
                children: [
                  if (model.busy) const LinearProgressIndicator(),
                  if (model.error != null)
                    Padding(
                      padding: const EdgeInsets.only(bottom: 6),
                      child: Text(
                        Api.errorMessage(model.error!),
                        style: TextStyle(
                          color: Theme.of(context).colorScheme.error,
                        ),
                      ),
                    ),
                  if (editing) ...[
                    if (!widget.wide &&
                        model.selected != null &&
                        model.photoSelected)
                      TextButton.icon(
                        onPressed: model.busy
                            ? null
                            : () => showStudioDialog<void>(
                                context: context,
                                builder: (dialog) => AlertDialog(
                                  title: const Text('폴라로이드 메모'),
                                  content: SizedBox(
                                    width: 330,
                                    child: _PhotoMemo(
                                      model: model,
                                      autofocus: true,
                                      labelled: false,
                                    ),
                                  ),
                                  actions: [
                                    FilledButton(
                                      onPressed: () => Navigator.pop(dialog),
                                      child: const Text('확인'),
                                    ),
                                  ],
                                ),
                              ),
                        icon: const Icon(Icons.tune),
                        label: const Text('폴라로이드 메모'),
                      )
                    else
                      const Text(
                        '붙인 스티커나 폴라로이드는 끌어서 옮길 수 있어요.',
                        style: TextStyle(color: Color(0xff59697a)),
                      ),
                  ] else if (widget.open) ...[
                    Text(
                      doc.pageLabel,
                      style: const TextStyle(fontWeight: FontWeight.w700),
                    ),
                    Wrap(
                      spacing: 8,
                      runSpacing: 5,
                      children: [
                        if (!widget.wide)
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
                      ],
                    ),
                  ],
                ],
              ),
      );
      return Stack(
        fit: StackFit.expand,
        children: [
          layout,
          if (!widget.wide && drawerOpen && _mobileDrawerOpen)
            Positioned(
              left: 8,
              right: 8,
              bottom: 6,
              child: IgnorePointer(
                ignoring: _mobileDragging,
                child: Opacity(
                  opacity: _mobileDragging ? 0 : 1,
                  child: _MobileTreasureTray(
                    drawer: drawer,
                    onClose: _toggleMobileDrawer,
                  ),
                ),
              ),
            ),
        ],
      );
    },
  );
}

/// A polaroid memo fits on the bottom border in one handwritten line:
/// 9 Hangul characters or 14 Latin letters (mixed text in proportion).
const polaroidCaptionLimit = 9;
const polaroidLatinLimit = 14;

/// Width of [text] in Hangul characters: narrow ASCII counts 9/14.
double polaroidCaptionWidth(String text) => text.runes.fold(
  0.0,
  (sum, rune) =>
      sum + (rune < 0x80 ? polaroidCaptionLimit / polaroidLatinLimit : 1),
);

class _CaptionLimit extends TextInputFormatter {
  const _CaptionLimit();

  @override
  TextEditingValue formatEditUpdate(
    TextEditingValue oldValue,
    TextEditingValue newValue,
  ) => polaroidCaptionWidth(newValue.text) <= polaroidCaptionLimit + 1e-6
      ? newValue
      : oldValue;
}

class _MobileTreasureTray extends StatelessWidget {
  const _MobileTreasureTray({required this.drawer, required this.onClose});

  final Widget drawer;
  final VoidCallback onClose;

  @override
  Widget build(BuildContext context) => Listener(
    behavior: HitTestBehavior.opaque,
    child: Material(
      color: const Color(0xfffdfaf3),
      borderRadius: BorderRadius.circular(14),
      elevation: 5,
      child: Padding(
        padding: const EdgeInsets.fromLTRB(12, 2, 10, 8),
        child: Column(
          mainAxisSize: MainAxisSize.min,
          crossAxisAlignment: CrossAxisAlignment.stretch,
          children: [
            Row(
              children: [
                const Expanded(
                  child: Text(
                    '눌러 붙이거나 길게 눌러 책으로 끌어요.',
                    style: TextStyle(fontSize: 12, color: studioInk),
                  ),
                ),
                IconButton(
                  tooltip: '보물함 닫기',
                  visualDensity: VisualDensity.compact,
                  onPressed: onClose,
                  icon: const Icon(Icons.close, size: 19),
                ),
              ],
            ),
            drawer,
          ],
        ),
      ),
    ),
  );
}

class StudioBookLayout extends StatefulWidget {
  const StudioBookLayout({
    super.key,
    required this.title,
    required this.wide,
    required this.board,
    this.footer,
    this.footerLabel,
    this.onFooterPressed,
    this.headerAction,
    this.subtitle,
    this.before,
    this.after,
    this.focus = false,
    this.onExitFocus,
  });

  final String title;
  final String? subtitle, footerLabel;
  final VoidCallback? onFooterPressed;

  /// Shows only the board, filling the screen, with a small floating bar to
  /// open the treasure box or leave this view.
  final bool focus;
  final VoidCallback? onExitFocus;
  final bool wide;
  final Widget board;
  final Widget? footer, before, after, headerAction;

  @override
  State<StudioBookLayout> createState() => _StudioBookLayoutState();
}

class _StudioBookLayoutState extends State<StudioBookLayout> {
  final _footer = GlobalKey();

  Widget _focused() => Stack(
    fit: StackFit.expand,
    children: [
      Padding(
        padding: EdgeInsets.fromLTRB(8, widget.wide ? 12 : 8, 8, 8),
        child: widget.board,
      ),
      // Phones keep the top for the page's edit bar.
      Positioned(
        top: widget.wide ? 8 : null,
        bottom: widget.wide ? null : 8,
        right: 8,
        child: Material(
          color: Colors.white.withValues(alpha: .92),
          elevation: 2,
          borderRadius: BorderRadius.circular(20),
          child: Row(
            mainAxisSize: MainAxisSize.min,
            children: [
              if (widget.footerLabel case final label?)
                TextButton.icon(
                  onPressed: widget.onFooterPressed ?? widget.onExitFocus,
                  icon: const Icon(Icons.inventory_2_outlined, size: 17),
                  label: Text(label),
                ),
              IconButton(
                tooltip: '다이어리만 보기 끄기',
                onPressed: widget.onExitFocus,
                icon: const Icon(Icons.fullscreen_exit),
              ),
            ],
          ),
        ),
      ),
    ],
  );

  @override
  Widget build(BuildContext context) => LayoutBuilder(
    builder: (context, constraints) {
      if (widget.focus) return _focused();
      final panel = widget.footer == null
          ? null
          : Padding(
              padding: const EdgeInsets.only(top: 12),
              child: StudioPanel(key: _footer, child: widget.footer!),
            );
      return SingleChildScrollView(
        child: Padding(
          padding: EdgeInsets.all(widget.wide ? 22 : 12),
          child: Column(
            crossAxisAlignment: CrossAxisAlignment.stretch,
            children: [
              SizedBox(
                // Fit the screen; scroll only on very short viewports.
                height: math.max(
                  constraints.maxHeight - (widget.wide ? 44 : 24),
                  widget.wide ? 461 : 380,
                ),
                child: Column(
                  crossAxisAlignment: CrossAxisAlignment.stretch,
                  children: [
                    Row(
                      children: [
                        Expanded(
                          child: Text(
                            widget.title,
                            maxLines: 1,
                            overflow: TextOverflow.ellipsis,
                            style: Theme.of(context).textTheme.headlineSmall
                                ?.copyWith(fontWeight: FontWeight.w700),
                          ),
                        ),
                        ?widget.headerAction,
                        if (widget.footerLabel case final label?)
                          GuideTarget(
                            id: 'layout.footer',
                            child: TextButton.icon(
                              onPressed: () {
                                if (widget.onFooterPressed case final action?) {
                                  action();
                                  return;
                                }
                                StudySession.instance.action('drawer_open');
                                final target = _footer.currentContext;
                                if (target != null) {
                                  Scrollable.ensureVisible(
                                    target,
                                    duration: const Duration(milliseconds: 280),
                                  );
                                }
                              },
                              style: TextButton.styleFrom(
                                visualDensity: VisualDensity.compact,
                                minimumSize: const Size(0, 34),
                                tapTargetSize: MaterialTapTargetSize.shrinkWrap,
                              ),
                              icon: const Icon(
                                Icons.inventory_2_outlined,
                                size: 17,
                              ),
                              label: Text(label),
                            ),
                          )
                        else if (!widget.wide)
                          const SizedBox(height: 34),
                      ],
                    ),
                    if (widget.subtitle != null)
                      Padding(
                        padding: const EdgeInsets.only(top: 3),
                        child: Text(
                          widget.subtitle!,
                          maxLines: 1,
                          overflow: TextOverflow.ellipsis,
                          style: const TextStyle(color: Color(0xff59697a)),
                        ),
                      )
                    else if (!widget.wide)
                      const SizedBox(height: 23),
                    const SizedBox(height: 12),
                    Expanded(
                      child: Row(
                        crossAxisAlignment: CrossAxisAlignment.stretch,
                        children: [
                          if (widget.before != null) ...[
                            widget.before!,
                            const SizedBox(width: 12),
                          ],
                          Expanded(child: widget.board),
                          if (widget.after != null) ...[
                            const SizedBox(width: 12),
                            widget.after!,
                          ],
                        ],
                      ),
                    ),
                    ?panel,
                  ],
                ),
              ),
            ],
          ),
        ),
      );
    },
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

/// Saves or discards changes before switching pages or returning to the shelf.
Future<void> _leaveDiaryEdit(
  BuildContext context,
  NotebookViewModel model,
  Future<void> Function() action,
) async {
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
  if (context.mounted) await action();
}

class _PagePicker extends StatelessWidget {
  const _PagePicker({required this.model, required this.notebookContext});
  final NotebookViewModel model;
  final BuildContext notebookContext;

  Future<void> _leaveEditThen(
    BuildContext context,
    Future<void> Function() action,
  ) {
    if (ModalRoute.of(context) is RawDialogRoute) {
      Navigator.pop(context);
    }
    return _leaveDiaryEdit(notebookContext, model, action);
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

/// Memo field for a selected polaroid.
class _PhotoMemo extends StatelessWidget {
  const _PhotoMemo({
    required this.model,
    this.autofocus = false,
    this.labelled = true,
  });
  final NotebookViewModel model;
  final bool autofocus, labelled;

  @override
  Widget build(BuildContext context) {
    final row = model.selected;
    if (row == null || !model.photoSelected) return const SizedBox.shrink();
    return TextFormField(
      key: ValueKey(row['id'] ?? model.selection),
      initialValue: row['caption'] as String? ?? '',
      autofocus: autofocus,
      inputFormatters: const [_CaptionLimit()],
      decoration: InputDecoration(
        labelText: labelled ? '폴라로이드 메모' : null,
        helperText: '한글 $polaroidCaptionLimit자, 영어 $polaroidLatinLimit자까지',
        isDense: true,
      ),
      onChanged: (value) => model.patch({'caption': value}),
    );
  }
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

/// A paper bookmark tab on the open page that starts editing it.
/// Tabs on the top edge of the page while reading: tape a polaroid on the
/// spot (camera or photo) and edit the page.
class _EditTab extends StatelessWidget {
  const _EditTab({required this.onEdit, required this.onAddPhoto});
  final VoidCallback? onEdit, onAddPhoto;

  Widget _tab({
    required String label,
    required String text,
    required IconData icon,
    required Color color,
    required VoidCallback? onTap,
  }) => Semantics(
    button: true,
    excludeSemantics: true,
    label: label,
    onTap: onTap,
    child: GestureDetector(
      onTap: onTap,
      child: MouseRegion(
        cursor: SystemMouseCursors.click,
        child: Container(
          padding: const EdgeInsets.fromLTRB(10, 12, 10, 8),
          decoration: BoxDecoration(
            color: color,
            borderRadius: const BorderRadius.vertical(
              bottom: Radius.circular(8),
            ),
            boxShadow: const [
              BoxShadow(
                color: Color(0x33000000),
                blurRadius: 4,
                offset: Offset(0, 2),
              ),
            ],
          ),
          child: Column(
            mainAxisSize: MainAxisSize.min,
            children: [
              Icon(icon, size: 17, color: Colors.white),
              const SizedBox(height: 2),
              Text(
                text,
                style: const TextStyle(color: Colors.white, fontSize: 12),
              ),
            ],
          ),
        ),
      ),
    ),
  );

  @override
  Widget build(BuildContext context) => Align(
    alignment: Alignment.topRight,
    child: Padding(
      padding: const EdgeInsets.only(right: 34),
      child: Row(
        mainAxisSize: MainAxisSize.min,
        crossAxisAlignment: CrossAxisAlignment.start,
        children: [
          _tab(
            label: '폴라로이드 바로 붙이기',
            text: '사진',
            icon: Icons.add_a_photo_outlined,
            color: const Color(0xff337668),
            onTap: onAddPhoto,
          ),
          const SizedBox(width: 6),
          _tab(
            label: '이 장 편집',
            text: '편집',
            icon: Icons.edit_outlined,
            color: studioAccent,
            onTap: onEdit,
          ),
        ],
      ),
    ),
  );
}

/// Edit controls taped to the bottom of the page being edited.
class _EditTools extends StatelessWidget {
  const _EditTools({
    required this.model,
    required this.wide,
    required this.onAddPhoto,
  });
  final NotebookViewModel model;
  final bool wide;

  /// Picks or takes a photo and tapes it on the page as a polaroid.
  final VoidCallback onAddPhoto;

  /// Text button on wide screens; on phones an icon with a tooltip so the
  /// whole bar fits on one line without scrolling.
  Widget _tool(IconData icon, String label, VoidCallback? onTap) => wide
      ? TextButton.icon(
          onPressed: onTap,
          icon: Icon(icon, size: 17),
          label: Text(label),
        )
      : IconButton(
          tooltip: label,
          onPressed: onTap,
          visualDensity: VisualDensity.compact,
          icon: Icon(icon, size: 20),
        );

  @override
  Widget build(BuildContext context) {
    final busy = model.busy;
    final buttons = <Widget>[
      _tool(Icons.add_a_photo_outlined, '폴라로이드', busy ? null : onAddPhoto),
      _tool(Icons.texture, '속지', busy ? null : () => _paper(context, model)),
      if (model.selected != null && model.photoSelected)
        _tool(
          Icons.linear_scale,
          '테이프',
          busy ? null : () => _tape(context, model),
        ),
      if (wide)
        TextButton(
          onPressed: busy ? null : model.cancel,
          child: const Text('취소'),
        )
      else
        IconButton(
          tooltip: '취소',
          onPressed: busy ? null : model.cancel,
          visualDensity: VisualDensity.compact,
          icon: const Icon(Icons.close, size: 20),
        ),
      FilledButton(
        onPressed: busy ? null : model.publish,
        style: FilledButton.styleFrom(
          padding: const EdgeInsets.symmetric(horizontal: 16),
          visualDensity: VisualDensity.compact,
        ),
        child: const Text('게시'),
      ),
    ];
    // On phones the bar sits at the top so it does not cover photos and
    // stickers near the bottom of the page.
    return Align(
      alignment: wide ? Alignment.bottomCenter : Alignment.topCenter,
      child: Padding(
        padding: EdgeInsets.fromLTRB(
          wide ? 16 : 8,
          wide ? 0 : 10,
          wide ? 16 : 8,
          wide ? 18 : 0,
        ),
        child: Material(
          color: const Color(0xf7fffaf0),
          elevation: 3,
          shadowColor: const Color(0x55000000),
          borderRadius: BorderRadius.circular(22),
          child: Padding(
            padding: const EdgeInsets.symmetric(horizontal: 6, vertical: 4),
            child: wide
                ? Wrap(
                    crossAxisAlignment: WrapCrossAlignment.center,
                    spacing: 2,
                    children: buttons,
                  )
                : Row(mainAxisSize: MainAxisSize.min, children: buttons),
          ),
        ),
      ),
    );
  }
}
