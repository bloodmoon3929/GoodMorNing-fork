import 'package:material_ui/material_ui.dart';

import 'book_board.dart';
import 'studio_shell.dart';
import 'study_session.dart';

/// The treasure box (내 보물함) kept open beside the diary. Switch between
/// stickers and polaroids; tap one to stick it on the page, or drag it onto
/// the spot where it should go.
class NotebookAssetDrawer extends StatefulWidget {
  const NotebookAssetDrawer({
    super.key,
    required this.stickers,
    required this.polaroids,
    required this.onAdd,
    required this.onAssets,
    this.onNewPolaroid,
    this.horizontal = false,
    this.dragOnHold = false,
    this.onDragActiveChanged,
    this.stickersOnly = false,
    this.header,
  });

  final List<Map<String, dynamic>> stickers, polaroids;

  /// Receives the tapped asset; its `kind` says sticker or photo.
  final ValueChanged<Map<String, dynamic>> onAdd;
  final VoidCallback onAssets;

  /// Uploads a new photo as a polaroid, when available.
  final VoidCallback? onNewPolaroid;

  /// A single scrolling row for narrow screens instead of a grid.
  final bool horizontal, stickersOnly, dragOnHold;
  final ValueChanged<bool>? onDragActiveChanged;

  /// Optional controls for the selected item, shown above the treasures.
  final Widget? header;

  @override
  State<NotebookAssetDrawer> createState() => _NotebookAssetDrawerState();
}

class _NotebookAssetDrawerState extends State<NotebookAssetDrawer> {
  bool polaroids = false;

  List<Map<String, dynamic>> get _items =>
      polaroids ? widget.polaroids : widget.stickers;

  Widget _tabs() => SegmentedButton<bool>(
    showSelectedIcon: false,
    style: const ButtonStyle(visualDensity: VisualDensity.compact),
    segments: [
      ButtonSegment(
        value: false,
        label: Text(
          '스티커 ${widget.stickers.length}',
          maxLines: 1,
          softWrap: false,
        ),
      ),
      ButtonSegment(
        value: true,
        label: Text(
          '폴라로이드 ${widget.polaroids.length}',
          maxLines: 1,
          softWrap: false,
        ),
      ),
    ],
    selected: {polaroids},
    onSelectionChanged: (value) {
      StudySession.instance.action(
        value.first ? 'drawer_polaroids' : 'drawer_stickers',
      );
      setState(() => polaroids = value.first);
    },
  );

  Widget _empty() => Center(
    child: Padding(
      padding: const EdgeInsets.all(8),
      child: Column(
        mainAxisSize: MainAxisSize.min,
        children: [
          Text(
            polaroids ? '아직 폴라로이드가 없어요.' : '아직 스티커가 없어요.',
            textAlign: TextAlign.center,
            style: const TextStyle(color: Color(0xff6d7684)),
          ),
          TextButton(
            onPressed: polaroids
                ? widget.onNewPolaroid ?? widget.onAssets
                : widget.onAssets,
            child: Text(polaroids ? '사진 올리기' : '스티커 만들기'),
          ),
        ],
      ),
    ),
  );

  Widget? _addTile() => polaroids && widget.onNewPolaroid != null
      ? Tooltip(
          message: '사진을 폴라로이드로 올리기',
          child: InkWell(
            borderRadius: BorderRadius.circular(10),
            onTap: widget.onNewPolaroid,
            child: DecoratedBox(
              decoration: BoxDecoration(
                borderRadius: BorderRadius.circular(10),
                border: Border.all(color: const Color(0xffc9b892)),
              ),
              child: const Center(
                child: Icon(Icons.add_a_photo_outlined, color: studioInk),
              ),
            ),
          ),
        )
      : null;

  /// Goes to the 내 보물함 page, e.g. to make a new sticker.
  Widget _openTreasureBox({bool compact = false}) => compact
      ? IconButton(
          tooltip: '내 보물함 가기',
          visualDensity: VisualDensity.compact,
          onPressed: widget.onAssets,
          icon: const Icon(Icons.open_in_new, size: 18),
        )
      : TextButton.icon(
          onPressed: widget.onAssets,
          style: TextButton.styleFrom(
            visualDensity: VisualDensity.compact,
            padding: const EdgeInsets.symmetric(horizontal: 8),
            tapTargetSize: MaterialTapTargetSize.shrinkWrap,
          ),
          icon: const Icon(Icons.open_in_new, size: 16),
          label: const Text('보물함 페이지'),
        );

  @override
  Widget build(BuildContext context) {
    final items = _items;
    final add = _addTile();
    final count = items.length + (add == null ? 0 : 1);
    Widget tile(int i) => add != null && i == 0
        ? add
        : _AssetTile(
            asset: items[add == null ? i : i - 1],
            polaroid: polaroids,
            dragOnHold: widget.dragOnHold,
            onDragActiveChanged: widget.onDragActiveChanged,
            onAdd: widget.onAdd,
          );
    if (widget.horizontal) {
      return Column(
        crossAxisAlignment: CrossAxisAlignment.start,
        mainAxisSize: MainAxisSize.min,
        children: [
          Row(
            children: [
              // On a narrow tray the tabs shrink rather than wrap their labels.
              Expanded(
                child: widget.stickersOnly
                    ? const SizedBox.shrink()
                    : Align(
                        alignment: Alignment.centerLeft,
                        child: FittedBox(fit: BoxFit.scaleDown, child: _tabs()),
                      ),
              ),
              _openTreasureBox(compact: true),
            ],
          ),
          const SizedBox(height: 6),
          SizedBox(
            height: 92,
            child: count == 0
                ? _empty()
                : ListView.separated(
                    scrollDirection: Axis.horizontal,
                    itemCount: count,
                    separatorBuilder: (_, _) => const SizedBox(width: 8),
                    itemBuilder: (_, i) => SizedBox(width: 76, child: tile(i)),
                  ),
          ),
        ],
      );
    }
    return Container(
      decoration: BoxDecoration(
        color: const Color(0xfffdfaf3),
        border: Border.all(color: studioLine),
        borderRadius: BorderRadius.circular(13),
        boxShadow: const [
          BoxShadow(
            color: Color(0x14000000),
            blurRadius: 8,
            offset: Offset(0, 3),
          ),
        ],
      ),
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.stretch,
        children: [
          Container(
            padding: const EdgeInsets.fromLTRB(12, 10, 6, 10),
            decoration: const BoxDecoration(
              color: Color(0xfff3ead8),
              borderRadius: BorderRadius.vertical(top: Radius.circular(12)),
            ),
            child: Row(
              children: [
                const Icon(
                  Icons.inventory_2_outlined,
                  size: 18,
                  color: studioInk,
                ),
                const SizedBox(width: 6),
                const Expanded(
                  child: Text(
                    '내 보물함',
                    style: TextStyle(fontWeight: FontWeight.w700),
                  ),
                ),
                _openTreasureBox(),
              ],
            ),
          ),
          if (widget.header != null)
            Padding(
              padding: const EdgeInsets.fromLTRB(12, 10, 12, 0),
              child: widget.header,
            ),
          if (!widget.stickersOnly)
            Padding(
              padding: const EdgeInsets.fromLTRB(10, 10, 10, 4),
              child: _tabs(),
            ),
          Padding(
            padding: const EdgeInsets.fromLTRB(12, 4, 12, 4),
            child: Text(
              widget.stickersOnly
                  ? '스티커를 눌러 사물함에 붙여요.'
                  : '눌러서 붙이거나 페이지로 끌어다 놓아요.',
              style: const TextStyle(fontSize: 12, color: Color(0xff6d7684)),
            ),
          ),
          Expanded(
            child: count == 0
                ? _empty()
                : GridView.builder(
                    padding: const EdgeInsets.fromLTRB(10, 4, 10, 12),
                    gridDelegate:
                        const SliverGridDelegateWithMaxCrossAxisExtent(
                          maxCrossAxisExtent: 96,
                          mainAxisSpacing: 8,
                          crossAxisSpacing: 8,
                          childAspectRatio: .82,
                        ),
                    itemCount: count,
                    itemBuilder: (_, i) => tile(i),
                  ),
          ),
        ],
      ),
    );
  }
}

class _AssetTile extends StatelessWidget {
  const _AssetTile({
    required this.asset,
    required this.polaroid,
    required this.dragOnHold,
    required this.onDragActiveChanged,
    required this.onAdd,
  });
  final Map<String, dynamic> asset;
  final bool polaroid, dragOnHold;
  final ValueChanged<bool>? onDragActiveChanged;
  final ValueChanged<Map<String, dynamic>> onAdd;

  @override
  Widget build(BuildContext context) {
    final image = NotebookImage(
      ref: {'__gmAsset': asset['id'], 'part': 'thumbnail'},
    );
    final thumbnail = polaroid
        ? Container(
            padding: const EdgeInsets.fromLTRB(4, 4, 4, 12),
            color: Colors.white,
            child: ClipRect(child: SizedBox.expand(child: image)),
          )
        : image;
    final name = asset['name'] as String? ?? '';
    final feedback = Transform.translate(
      offset: const Offset(-36, -36),
      child: SizedBox.square(
        dimension: 72,
        child: Opacity(opacity: .85, child: thumbnail),
      ),
    );
    final placeholder = Opacity(opacity: .35, child: _face(thumbnail, name));
    final tile = Tooltip(
      message: polaroid ? '폴라로이드 붙이기' : '$name 붙이기',
      child: InkWell(
        borderRadius: BorderRadius.circular(10),
        onTap: () => onAdd(asset),
        child: _face(thumbnail, name),
      ),
    );
    if (dragOnHold) {
      return LongPressDraggable<Map<String, dynamic>>(
        data: asset,
        delay: const Duration(milliseconds: 360),
        maxSimultaneousDrags: 1,
        onDragStarted: () => onDragActiveChanged?.call(true),
        onDragEnd: (_) => onDragActiveChanged?.call(false),
        dragAnchorStrategy: pointerDragAnchorStrategy,
        feedback: feedback,
        childWhenDragging: placeholder,
        child: tile,
      );
    }
    return Draggable<Map<String, dynamic>>(
      data: asset,
      maxSimultaneousDrags: 1,
      dragAnchorStrategy: pointerDragAnchorStrategy,
      feedback: feedback,
      childWhenDragging: placeholder,
      child: tile,
    );
  }

  Widget _face(Widget thumbnail, String name) => Container(
    padding: const EdgeInsets.all(5),
    decoration: BoxDecoration(
      color: polaroid ? const Color(0xfff1ece2) : Colors.white,
      borderRadius: BorderRadius.circular(10),
      border: Border.all(color: studioLine),
    ),
    child: Column(
      children: [
        Expanded(child: thumbnail),
        if (!polaroid) ...[
          const SizedBox(height: 3),
          Text(
            name,
            maxLines: 1,
            overflow: TextOverflow.ellipsis,
            style: const TextStyle(fontSize: 11),
          ),
        ],
      ],
    ),
  );
}
