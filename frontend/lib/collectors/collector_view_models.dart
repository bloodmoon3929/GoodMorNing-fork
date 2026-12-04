import 'dart:math';

import 'package:flutter/foundation.dart';

import 'collector_repository.dart';

class BrowseViewModel extends ChangeNotifier {
  BrowseViewModel(this.repository);

  final CollectorRepository repository;
  List<({CollectorCard card, bool own})> cards = [];
  bool busy = false, _disposed = false;
  Object? error;

  Future<void> load() => _run(repository.browse);
  Future<void> publish(String page) =>
      _run(() => repository.publishBrowse(page));
  Future<void> withdraw(CollectorCard card) =>
      _run(() => repository.withdrawBrowse(card));

  Future<void> _run(
    Future<List<({CollectorCard card, bool own})>> Function() request,
  ) async {
    if (busy || _disposed) return;
    busy = true;
    error = null;
    notifyListeners();
    try {
      cards = await request();
    } catch (failure) {
      error = failure;
    } finally {
      busy = false;
      if (!_disposed) notifyListeners();
    }
  }

  @override
  void dispose() {
    _disposed = true;
    super.dispose();
  }
}

class CollectorDiaryViewModel extends ChangeNotifier {
  CollectorDiaryViewModel(this.repository, this.card);
  final CollectorRepository repository;
  final CollectorCard card;
  Map<String, dynamic>? diary;
  Object? error;
  bool busy = false, _disposed = false;

  Future<void> load() => _run(() async => diary = await repository.diary(card));
  Future<void> request() => _run(() async {
    await repository.requestFriend(card);
    diary = await repository.diary(card);
  });
  Future<void> accept(String thread) => _run(() async {
    await repository.respond(thread, true);
    diary = await repository.diary(card);
  });

  Future<void> _run(Future<void> Function() action) async {
    if (busy) return;
    busy = true;
    error = null;
    notifyListeners();
    try {
      await action();
    } catch (failure) {
      error = failure;
    } finally {
      busy = false;
      if (!_disposed) notifyListeners();
    }
  }

  @override
  void dispose() {
    _disposed = true;
    super.dispose();
  }
}

typedef GoodsAttachment = ({int slot, String revision, String title});

class CollectorChatViewModel extends ChangeNotifier {
  CollectorChatViewModel(this.repository, this.thread, this.goods);
  final CollectorRepository repository;
  final String thread;
  GoodsAttachment? goods;
  static final _random = Random.secure();

  List<Map<String, dynamic>> messages = [];
  bool hasMore = false, loading = false, sending = false, _disposed = false;
  Object? error;
  String? _pendingId, _pendingText;

  static String _id() {
    final bytes = List.generate(16, (_) => _random.nextInt(256));
    bytes[6] = 0x40 | (bytes[6] & 0x0f);
    bytes[8] = 0x80 | (bytes[8] & 0x3f);
    final text = bytes
        .map((byte) => byte.toRadixString(16).padLeft(2, '0'))
        .join();
    return '${text.substring(0, 8)}-${text.substring(8, 12)}-${text.substring(12, 16)}-${text.substring(16, 20)}-${text.substring(20)}';
  }

  Future<void> refresh({bool previous = false}) async {
    if (loading || previous && (!hasMore || messages.isEmpty)) return;
    loading = true;
    if (!_disposed) notifyListeners();
    try {
      final result = await repository.messages(
        thread,
        before: previous ? messages.first['id'] : null,
      );
      final rows = List<Map<String, dynamic>>.from(result['messages']);
      if (previous || messages.isEmpty) hasMore = result['has_more'] == true;
      messages = {
        for (final row
            in previous ? [...rows, ...messages] : [...messages, ...rows])
          row['id']: row,
      }.values.toList();
      if (_pendingId == null) error = null;
    } catch (failure) {
      error = failure;
    } finally {
      loading = false;
      if (!_disposed) notifyListeners();
    }
  }

  void removeGoods() {
    if (sending) return;
    goods = null;
    _pendingId = null;
    notifyListeners();
  }

  Future<bool> send(String input) async {
    final text = input.trim();
    if (text.isEmpty || sending) return false;
    if (_pendingText != text) _pendingId = null;
    final id = _pendingId ??= _id();
    _pendingText = text;
    sending = true;
    error = null;
    notifyListeners();
    try {
      await repository.send(thread, id, text, goods: goods);
      _pendingId = null;
      goods = null;
      if (!_disposed) await refresh();
      return true;
    } catch (failure) {
      error = failure;
      return false;
    } finally {
      sending = false;
      if (!_disposed) notifyListeners();
    }
  }

  @override
  void dispose() {
    _disposed = true;
    super.dispose();
  }
}
