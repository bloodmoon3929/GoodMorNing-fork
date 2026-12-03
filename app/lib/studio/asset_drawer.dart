import 'package:material_ui/material_ui.dart';

import 'book_board.dart';
import 'studio_shell.dart';

/// Sticker assets offered while decorating the diary. The drawer stays open
/// beside the book: tap a sticker to stick it on the page, or drag it onto
/// the spot where it should go.
class NotebookAssetDrawer extends StatelessWidget {
  const NotebookAssetDrawer({
    super.key,
    required this.assets,
    required this.onAdd,
    required this.onAssets,
    this.horizontal = false,
    this.header,
  });

  final List<Map<String, dynamic>> assets;
  final ValueChanged<Map<String, dynamic>> onAdd;
  final VoidCallback onAssets;

  /// A single scrolling row for narrow screens instead of a grid.
  final bool horizontal;

  /// Optional controls for the selected item, shown above the stickers.
  final Widget? header;

  @override
  Widget build(BuildContext context) {
    final empty = Center(
      child: Padding(
        padding: const EdgeInsets.all(8),
        child: Column(
          mainAxisSize: MainAxisSize.min,
          children: [
            const Text(
              '아직 스티커가 없어요.',
              textAlign: TextAlign.center,
              style: TextStyle(color: Color(0xff6d7684)),
            ),
            TextButton(onPressed: onAssets, child: const Text('스티커 만들기')),
          ],
        ),
      ),
    );
    if (horizontal) {
      return SizedBox(
        height: 92,
        child: assets.isEmpty
            ? empty
            : ListView.separated(
                scrollDirection: Axis.horizontal,
                itemCount: assets.length,
                separatorBuilder: (_, _) => const SizedBox(width: 8),
                itemBuilder: (_, i) => SizedBox(
                  width: 76,
                  child: _AssetTile(asset: assets[i], onAdd: onAdd),
                ),
              ),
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
                Expanded(
                  child: Text(
                    '내 보물함 · ${assets.length}',
                    style: const TextStyle(fontWeight: FontWeight.w700),
                  ),
                ),
                IconButton(
                  tooltip: '내 보물함 열기',
                  visualDensity: VisualDensity.compact,
                  icon: const Icon(Icons.open_in_new, size: 17),
                  onPressed: onAssets,
                ),
              ],
            ),
          ),
          if (header != null)
            Padding(
              padding: const EdgeInsets.fromLTRB(12, 10, 12, 0),
              child: header,
            ),
          const Padding(
            padding: EdgeInsets.fromLTRB(12, 8, 12, 4),
            child: Text(
              '눌러서 붙이거나 페이지로 끌어다 놓아요.',
              style: TextStyle(fontSize: 12, color: Color(0xff6d7684)),
            ),
          ),
          Expanded(
            child: assets.isEmpty
                ? empty
                : GridView.builder(
                    padding: const EdgeInsets.fromLTRB(10, 4, 10, 12),
                    gridDelegate:
                        const SliverGridDelegateWithMaxCrossAxisExtent(
                          maxCrossAxisExtent: 96,
                          mainAxisSpacing: 8,
                          crossAxisSpacing: 8,
                          childAspectRatio: .82,
                        ),
                    itemCount: assets.length,
                    itemBuilder: (_, i) =>
                        _AssetTile(asset: assets[i], onAdd: onAdd),
                  ),
          ),
        ],
      ),
    );
  }
}

class _AssetTile extends StatelessWidget {
  const _AssetTile({required this.asset, required this.onAdd});
  final Map<String, dynamic> asset;
  final ValueChanged<Map<String, dynamic>> onAdd;

  @override
  Widget build(BuildContext context) {
    final thumbnail = NotebookImage(ref: {'__gmAsset': asset['id']});
    final name = asset['name'] as String? ?? '';
    return Draggable<Map<String, dynamic>>(
      data: asset,
      dragAnchorStrategy: pointerDragAnchorStrategy,
      feedback: Transform.translate(
        offset: const Offset(-36, -36),
        child: SizedBox.square(
          dimension: 72,
          child: Opacity(opacity: .85, child: thumbnail),
        ),
      ),
      childWhenDragging: Opacity(opacity: .35, child: _face(thumbnail, name)),
      child: Tooltip(
        message: '$name 붙이기',
        child: InkWell(
          borderRadius: BorderRadius.circular(10),
          onTap: () => onAdd(asset),
          child: _face(thumbnail, name),
        ),
      ),
    );
  }

  Widget _face(Widget thumbnail, String name) => Container(
    padding: const EdgeInsets.all(5),
    decoration: BoxDecoration(
      color: Colors.white,
      borderRadius: BorderRadius.circular(10),
      border: Border.all(color: studioLine),
    ),
    child: Column(
      children: [
        Expanded(child: thumbnail),
        const SizedBox(height: 3),
        Text(
          name,
          maxLines: 1,
          overflow: TextOverflow.ellipsis,
          style: const TextStyle(fontSize: 11),
        ),
      ],
    ),
  );
}
