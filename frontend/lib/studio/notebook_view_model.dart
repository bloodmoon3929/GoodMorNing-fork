import 'dart:convert';

import 'package:flutter/foundation.dart';

import 'notebook_model.dart';

class NotebookViewModel extends ChangeNotifier {
  NotebookViewModel(this.store, {this.onAction});

  final void Function(String)? onAction;

  final NotebookStore store;
  List<String> pages = [firstNotebookPage];
  NotebookDocument? document;
  NotebookDocument? draft;
  bool busy = false;
  Object? error;
  int? selection;
  String coverTitle = defaultCoverTitle;
  static const defaultCoverTitle = '나의 수집 다이어리';

  /// Cover design name (see coverPalettes); the server stores it per diary.
  String coverDesign = defaultCoverDesign;
  static const defaultCoverDesign = 'forest';

  Future<void> loadCover() async {
    final revision = _coverRevision;
    try {
      final cover = await store.read(diaryCoverPage);
      if (_disposed || revision != _coverRevision) return;
      final title = cover.data['title'];
      coverTitle = title is String && title.isNotEmpty
          ? title
          : defaultCoverTitle;
      final design = cover.data['design'];
      coverDesign = design is String && design.isNotEmpty
          ? design
          : defaultCoverDesign;
      notifyListeners();
    } catch (_) {
      // The cover can still open with its default title.
    }
  }

  int _coverRevision = 0;

  Future<void> renameCover(String title) => saveCover(title, coverDesign);

  /// Saves the cover title and design together.
  Future<void> saveCover(String title, String design) async {
    onAction?.call('diary_rename');
    final revision = ++_coverRevision;
    await store.write(
      NotebookDocument(diaryCoverPage, {'title': title, 'design': design}),
    );
    if (_disposed || revision != _coverRevision) return;
    coverTitle = title.isEmpty ? defaultCoverTitle : title;
    coverDesign = design;
    notifyListeners();
  }

  /// Pages read so far in this diary, so neighbours can be drawn while a
  /// page turns. Cleared whenever the diary changes.
  final Map<String, NotebookDocument> _pagesRead = {};
  int _diaryEpoch = 0;

  /// The page [offset] places from the open one, if it has been read.
  NotebookDocument? neighbour(int offset) {
    final index = pages.indexOf(document?.key ?? '');
    if (index < 0) return null;
    final position = index + offset;
    if (position < 0 || position >= pages.length) return null;
    return _pagesRead[pages[position]];
  }

  bool get atFirstPage =>
      document != null && pages.isNotEmpty && document!.key == pages.first;

  Future<void> _readNeighbours() async {
    final epoch = _diaryEpoch;
    final index = pages.indexOf(document?.key ?? '');
    if (index < 0) return;
    final nearbyKeys = [
      for (final offset in const [-1, 1, -2])
        if (index + offset >= 0 && index + offset < pages.length)
          pages[index + offset],
    ].where((key) => !_pagesRead.containsKey(key));
    await Future.wait(
      nearbyKeys.map((key) async {
        try {
          final page = await store.read(key);
          if (!_disposed && epoch == _diaryEpoch) _pagesRead[key] = page;
        } catch (_) {
          // The ordinary page load can retry a missing preview.
        }
      }),
    );
  }

  /// Page list fetched ahead of time by [prefetch], used by the next open.
  Future<List<String>>? _keysAhead;

  /// Reads the page a closed diary will open on, and the page list, while
  /// the shelf is still on screen, so opening the cover is immediate.
  /// Returns that page (for warming its images), or null on failure.
  Future<NotebookDocument?> prefetch() async {
    if (busy || editing) return null;
    final epoch = _diaryEpoch;
    final key = document?.key ?? firstNotebookPage;
    _keysAhead ??= store.keys();
    try {
      final page = _pagesRead[key] ?? await store.read(key);
      if (_disposed || epoch != _diaryEpoch) return null;
      _pagesRead[key] = page;
      return page;
    } catch (_) {
      _keysAhead = null;
      return null;
    }
  }

  bool photoSelected = false;
  int _operation = 0;
  bool _disposed = false;

  NotebookDocument? get visible => draft ?? document;
  bool get editing => draft != null;

  /// Whether the draft differs from what is saved. A draft of a page that is
  /// not open yet counts as changed once something is on it.
  bool get dirty {
    final value = draft;
    if (value == null) return false;
    final saved = document;
    if (saved == null || saved.key != value.key) {
      return value.items.isNotEmpty || value.photos.isNotEmpty;
    }
    return jsonEncode(value.data) != jsonEncode(saved.data);
  }

  void reset() {
    _operation++;
    _coverRevision++;
    coverTitle = defaultCoverTitle;
    coverDesign = defaultCoverDesign;
    busy = false;
    error = null;
    pages = [firstNotebookPage];
    _pagesRead.clear();
    _keysAhead = null;
    _diaryEpoch++;
    document = null;
    draft = null;
    selection = null;
    notifyListeners();
  }

  Future<bool> open(String key, {bool refreshPages = false}) async {
    if (busy || editing) return false;
    final operation = ++_operation;
    busy = true;
    error = null;
    notifyListeners();
    try {
      // Read the page and the page list together; use anything prefetched.
      final ahead = refreshPages ? _keysAhead : null;
      _keysAhead = null;
      final cached = _pagesRead[key];
      final results = await Future.wait<Object>([
        cached != null ? Future.value(cached) : store.read(key),
        refreshPages ? (ahead ?? store.keys()) : Future.value(pages),
      ]);
      final result = results[0] as NotebookDocument;
      final keys = results[1] as List<String>;
      if (_disposed || operation != _operation) return false;
      pages = [
        firstNotebookPage,
        ...keys.where((k) => k.startsWith('page:')).toSet().toList()
          ..sort((a, b) => _pageNumber(a).compareTo(_pageNumber(b))),
      ];
      document = result;
      _pagesRead[key] = result;
      // Show the page now; neighbours load behind it for the next turn.
      final epoch = _diaryEpoch;
      _readNeighbours().then((_) {
        if (!_disposed && epoch == _diaryEpoch) notifyListeners();
      });
      return true;
    } catch (failure) {
      if (!_disposed && operation == _operation) error = failure;
      return false;
    } finally {
      if (!_disposed && operation == _operation) {
        busy = false;
        notifyListeners();
      }
    }
  }

  int _pageNumber(String key) => int.tryParse(key.split(':').last) ?? 1;

  Future<bool> turn(int direction) async {
    final index = pages.indexOf(document?.key ?? '');
    if (index < 0) return false;
    final next = index + direction;
    if (direction == 1 && next == pages.length) return newPage();
    onAction?.call(direction > 0 ? 'page_next' : 'page_previous');
    return next >= 0 && next < pages.length && await open(pages[next]);
  }

  Future<bool> newPage() async {
    if (busy || editing) return false;
    onAction?.call('diary_page_add');
    return _write(store.append);
  }

  void edit() {
    if (busy || document == null) return;
    onAction?.call(document!.key == cabinetPage ? 'safe_edit' : 'diary_edit');
    draft = document!.copy();
    error = null;
    notifyListeners();
  }

  void cancel() {
    if (busy) return;
    if (draft != null) onAction?.call('edit_cancel');
    draft = null;
    selection = null;
    error = null;
    notifyListeners();
  }

  Future<bool> publish() async {
    final value = draft;
    if (busy || value == null) return false;
    onAction?.call(value.key == cabinetPage ? 'safe_save' : 'diary_save');
    return _write(() async {
      await store.write(value);
      return value;
    });
  }

  Future<bool> _write(Future<NotebookDocument> Function() save) async {
    final operation = ++_operation;
    error = null;
    busy = true;
    notifyListeners();
    try {
      final value = await save();
      if (_disposed || operation != _operation) return false;
      document = value;
      if (value.key != cabinetPage) _pagesRead[value.key] = value;
      draft = null;
      selection = null;
      if (value.key != cabinetPage && !pages.contains(value.key)) {
        pages = [...pages, value.key];
      }
      if (value.key != cabinetPage) await _readNeighbours();
      return !_disposed && operation == _operation;
    } catch (failure) {
      if (!_disposed && operation == _operation) error = failure;
      return false;
    } finally {
      if (!_disposed && operation == _operation) {
        busy = false;
        notifyListeners();
      }
    }
  }

  void setCabinetStyle(String field, String value) {
    if (busy || draft?.key != cabinetPage) return;
    onAction?.call('safe_style');
    draft!.data['cabinetStyle'] = {...draft!.cabinetStyle, field: value};
    notifyListeners();
  }

  void setPaperStyle(String field, String value) {
    if (busy || draft == null) return;
    onAction?.call('diary_paper_style');
    final style = draft!.data['paperStyle'] as Map? ?? {};
    draft!.data['paperStyle'] = {...style, field: value};
    notifyListeners();
  }

  List<Map<String, dynamic>> _rows(bool photo) =>
      photo ? draft!.photos : draft!.items;

  bool add(Map<String, dynamic> item, {bool photo = false}) {
    if (busy || draft == null) return false;
    final rows = _rows(photo);
    if (rows.length >= (photo ? 100 : 60)) return false;
    final board = draft!.key == cabinetPage ? 'safe' : 'diary';
    onAction?.call('${board}_attach_${photo ? 'polaroid' : 'sticker'}');
    final offset = (rows.length % 5) * 8;
    rows.add({
      'id': DateTime.now().microsecondsSinceEpoch.toString(),
      'x': 18 + offset,
      'y': 20 + offset,
      'size': photo ? 35 : 23,
      'rotation': 0,
      ...item,
    });
    draft!.data[photo ? 'diaryLayout' : 'items'] = rows;
    select(rows.length - 1, photo: photo);
    return true;
  }

  /// Selects a placed item and brings it to the front of its layer (photos
  /// stay under stickers), so the one being pressed is drawn on top.
  void select(int index, {bool photo = false}) {
    if (busy || draft == null) return;
    final rows = _rows(photo);
    if (index < 0 || index >= rows.length) return;
    if (index != rows.length - 1) {
      rows.add(rows.removeAt(index));
      draft!.data[photo ? 'diaryLayout' : 'items'] = rows;
      index = rows.length - 1;
    }
    selection = index;
    photoSelected = photo;
    notifyListeners();
  }

  Map<String, dynamic>? get selected {
    if (draft == null || selection == null) return null;
    return _rows(photoSelected).elementAtOrNull(selection!);
  }

  void patch(Map<String, dynamic> changes) {
    final item = selected;
    if (busy || item == null) return;
    item.addAll(changes);
    notifyListeners();
  }

  void remove() {
    if (busy || selected == null) return;
    onAction?.call('placement_remove');
    final rows = _rows(photoSelected)..removeAt(selection!);
    draft!.data[photoSelected ? 'diaryLayout' : 'items'] = rows;
    selection = null;
    notifyListeners();
  }

  @override
  void dispose() {
    _disposed = true;
    super.dispose();
  }
}
