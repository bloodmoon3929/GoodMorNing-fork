import 'package:flutter/foundation.dart';

import 'collector_repository.dart';

class BrowseViewModel extends ChangeNotifier {
  BrowseViewModel(this.repository);

  final CollectorRepository repository;
  List<({CollectorCard card, bool own})> cards = [];
  bool busy = false, _disposed = false;
  Object? error;

  Future<void> load() => _run(repository.browse);
  Future<void> publish(String book) =>
      _run(() => repository.publishBrowse(book));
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
