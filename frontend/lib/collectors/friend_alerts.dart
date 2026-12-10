import 'dart:async';
import 'dart:convert';

import 'package:flutter/foundation.dart';
import 'package:web/web.dart' as web;

import '../api.dart';
import 'collector_repository.dart';

/// Tells the member when a friend comes by: a new friend request or a new
/// note in their diary's guestbook. The server keeps no "read" state, so the
/// browser remembers which requests and notes it has already shown.
class FriendAlerts extends ChangeNotifier {
  FriendAlerts._();
  static final instance = FriendAlerts._();

  static const _requestsKey = 'gm-seen-friend-requests-v1';
  static const _notesKey = 'gm-seen-guestbook-v1';
  static const _interval = Duration(seconds: 45);

  /// Friend requests and guestbook notes not seen yet.
  int requests = 0, notes = 0;
  int get count => requests + notes;

  /// Bumped when something new arrives, so the app can show a notice once.
  int arrivalSerial = 0;
  String? arrival;

  Timer? _timer;
  bool _checking = false;
  Set<String> _requestIds = {}, _noteIds = {};

  bool get _member => Api.token.startsWith('member.');

  void start() {
    _timer ??= Timer.periodic(_interval, (_) => check());
    check();
  }

  void stop() {
    _timer?.cancel();
    _timer = null;
  }

  Set<String> _seen(String key) {
    try {
      final raw = web.window.localStorage.getItem(key);
      return raw == null ? {} : Set<String>.from(jsonDecode(raw) as List);
    } catch (_) {
      return {};
    }
  }

  void _remember(String key, Set<String> ids) {
    try {
      // Keep only what still exists so the list cannot grow forever.
      web.window.localStorage.setItem(key, jsonEncode(ids.toList()));
    } catch (_) {
      /* Private browsing: the badge simply returns next visit. */
    }
  }

  Future<void> check() async {
    if (_checking || !_member) {
      if (!_member && count > 0) {
        requests = notes = 0;
        notifyListeners();
      }
      return;
    }
    _checking = true;
    try {
      final friends = await const CollectorRepository().friends();
      final book = await Api.get('/api/collectors/guestbook');
      _requestIds = {
        for (final friend in friends)
          if (friend['state'] == 'received') '${friend['thread']}',
      };
      final entries = book is Map && book['entries'] is List
          ? List<Map>.from(book['entries'] as List)
          : const <Map>[];
      _noteIds = {
        for (final entry in entries)
          if (entry['own'] != true) '${entry['author_id']}:${entry['note']}',
      };
      final newRequests = _requestIds.difference(_seen(_requestsKey));
      final newNotes = _noteIds.difference(_seen(_notesKey));
      final grew = newRequests.length > requests || newNotes.length > notes;
      requests = newRequests.length;
      notes = newNotes.length;
      if (grew) {
        arrival = newRequests.isNotEmpty
            ? '친구 요청이 왔어요!'
            : '친구가 내 다이어리 방명록에 글을 남겼어요!';
        arrivalSerial++;
      }
      notifyListeners();
    } catch (_) {
      /* Try again at the next interval. */
    } finally {
      _checking = false;
    }
  }

  /// The friend list was opened: its requests count as seen.
  void markRequestsSeen() {
    _remember(_requestsKey, _requestIds);
    if (requests == 0) return;
    requests = 0;
    notifyListeners();
  }

  /// The member's own guestbook was opened.
  void markNotesSeen() {
    _remember(_notesKey, _noteIds);
    if (notes == 0) return;
    notes = 0;
    notifyListeners();
  }
}
