import 'dart:math' as math;
import 'dart:ui' show PointerDeviceKind;

import 'package:material_ui/material_ui.dart';

import 'notebook_view_model.dart';
import 'studio_art.dart';
import 'studio_shell.dart';

/// A single row with one cover centred at each resting position.
class DiaryShelf extends StatefulWidget {
  const DiaryShelf({
    super.key,
    required this.books,
    required this.selectedId,
    required this.selectedCover,
    required this.viewportFraction,
    required this.onSelect,
    required this.onNew,
  });

  final List<Map<String, dynamic>> books;
  final String selectedId;
  final Widget selectedCover;
  final double viewportFraction;
  final ValueChanged<String> onSelect;
  final VoidCallback onNew;

  @override
  State<DiaryShelf> createState() => _DiaryShelfState();
}

class _DiaryShelfState extends State<DiaryShelf> {
  List<Map<String, dynamic>> get _books => [
    if (!widget.books.any((row) => row['id'] == widget.selectedId))
      {'id': widget.selectedId, 'title': NotebookViewModel.defaultCoverTitle},
    ...widget.books,
  ];
  int get _selected =>
      _books.indexWhere((row) => row['id'] == widget.selectedId);
  late final _pages = PageController(
    initialPage: _selected,
    keepPage: false,
    viewportFraction: widget.viewportFraction,
  );
  bool _scrolling = false;

  @override
  void didUpdateWidget(DiaryShelf oldWidget) {
    super.didUpdateWidget(oldWidget);
    if (widget.selectedId == oldWidget.selectedId &&
        identical(widget.books, oldWidget.books)) {
      return;
    }
    WidgetsBinding.instance.addPostFrameCallback((_) {
      if (!mounted || !_pages.hasClients || _pages.page?.round() == _selected) {
        return;
      }
      _pages.jumpToPage(_selected);
    });
  }

  @override
  void dispose() {
    _pages.dispose();
    super.dispose();
  }

  bool _handleScroll(ScrollNotification event) {
    if (event.depth != 0) return false;
    if (event is ScrollStartNotification) setState(() => _scrolling = true);
    if (event is! ScrollEndNotification) return false;
    setState(() => _scrolling = false);
    final index = _pages.page?.round() ?? _selected;
    if (index < _books.length && index != _selected) {
      widget.onSelect(_books[index]['id'] as String);
    }
    return false;
  }

  void _centre(int index) => _pages.animateToPage(
    index,
    duration: const Duration(milliseconds: 260),
    curve: Curves.easeOutCubic,
  );

  @override
  Widget build(BuildContext context) =>
      NotificationListener<ScrollNotification>(
        onNotification: _handleScroll,
        child: ScrollConfiguration(
          behavior: ScrollConfiguration.of(context).copyWith(
            dragDevices: {
              ...ScrollConfiguration.of(context).dragDevices,
              PointerDeviceKind.mouse,
            },
          ),
          child: PageView.builder(
            controller: _pages,
            itemCount: _books.length + 1,
            itemBuilder: (context, index) => LayoutBuilder(
              builder: (context, size) {
                final width = math.min(
                  310.0,
                  math.min(size.maxWidth - 18, size.maxHeight * .59),
                );
                return Center(
                  child: SizedBox(
                    width: width,
                    height: width / .64,
                    child: _tile(index),
                  ),
                );
              },
            ),
          ),
        ),
      );

  Widget _tile(int index) {
    if (index == _selected) {
      return IgnorePointer(ignoring: _scrolling, child: widget.selectedCover);
    }
    if (index == _books.length) return _newDiary();
    final title = _books[index]['title'] as String;
    return Semantics(
      button: true,
      label: '$title 선택',
      excludeSemantics: true,
      child: GestureDetector(
        onTap: () => _centre(index),
        child: DiaryCover(
          title: title,
          design: _books[index]['design'] as String?,
        ),
      ),
    );
  }

  Widget _newDiary() => OutlinedButton(
    onPressed: widget.onNew,
    style: OutlinedButton.styleFrom(
      shape: RoundedRectangleBorder(borderRadius: BorderRadius.circular(14)),
      side: const BorderSide(color: studioLine, width: 2),
    ),
    child: const Column(
      mainAxisSize: MainAxisSize.min,
      children: [
        Icon(Icons.add, size: 28),
        SizedBox(height: 8),
        Text('새 다이어리'),
      ],
    ),
  );
}
