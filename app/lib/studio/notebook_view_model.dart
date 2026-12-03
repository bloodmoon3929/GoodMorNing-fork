import 'dart:convert';

import 'package:flutter/foundation.dart';

import 'notebook_model.dart';

class NotebookViewModel extends ChangeNotifier {
  NotebookViewModel(this.store);

  final NotebookStore store;
  List<String> pages = [firstNotebookPage];
  NotebookDocument? document;
  NotebookDocument? draft;
  bool busy = false;
  Object? error;
  int? selection;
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
    busy = false;
    error = null;
    pages = [firstNotebookPage];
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
      final result = await store.read(key);
      final keys = refreshPages ? await store.keys() : pages;
      if (_disposed || operation != _operation) return false;
      pages = [
        firstNotebookPage,
        ...keys.where((k) => k.startsWith('page:')).toSet().toList()
          ..sort((a, b) => _pageNumber(a).compareTo(_pageNumber(b))),
      ];
      document = result;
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
    return next >= 0 && next < pages.length && await open(pages[next]);
  }

  Future<void> newPage() async {
    if (busy || editing) return;
    final next = _pageNumber(pages.last) + 1;
    if (next > 9999) return;
    // Keep the previously open page until the new draft publishes.
    draft = NotebookDocument('page:$next', null);
    selection = null;
    error = null;
    notifyListeners();
  }

  void edit() {
    if (busy || document == null) return;
    draft = document!.copy();
    error = null;
    notifyListeners();
  }

  void cancel() {
    if (busy) return;
    draft = null;
    selection = null;
    error = null;
    notifyListeners();
  }

  Future<bool> publish() async {
    final value = draft;
    if (busy || value == null) return false;
    final operation = ++_operation;
    error = null;
    busy = true;
    notifyListeners();
    try {
      await store.write(value);
      if (_disposed || operation != _operation) return false;
      document = value;
      draft = null;
      selection = null;
      if (value.key != cabinetPage && !pages.contains(value.key)) {
        pages = [...pages, value.key];
      }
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

  void setCabinetStyle(String field, String value) {
    if (busy || draft?.key != cabinetPage) return;
    draft!.data['cabinetStyle'] = {...draft!.cabinetStyle, field: value};
    notifyListeners();
  }

  void setPaperStyle(String field, String value) {
    if (busy || draft == null) return;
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

  void select(int index, {bool photo = false}) {
    if (busy || draft == null) return;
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
