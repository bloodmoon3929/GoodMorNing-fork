import 'package:material_ui/material_ui.dart';
import 'package:web/web.dart' as web;

import '../api.dart';
import '../studio/sample_notebooks.dart';
import 'collector_records.dart';
import 'collector_repository.dart';

const etriDemoCollector = CollectorCard(
  'etri-demo',
  'ETRI 더미 수집가',
  'ETRI 더미 다이어리',
);

/// Keeps the synthetic collector visible in all of the browser's social
/// screens without creating a real collector or friend request on the server.
class EtriDemo {
  const EtriDemo(this.nickname);

  static Future<EtriDemo> forAccount() async {
    final account = await Api.get('/auth/me');
    return EtriDemo(nicknameOf(account));
  }

  static String nicknameOf(Map account) =>
      (account['name'] ?? account['nickname']) as String? ?? '시연 방문자';

  final String nickname;
  web.Storage get _storage => web.window.localStorage;
  String _key(String field) => 'goodmorning-etri-$field:$nickname';

  bool get isFriend => _storage.getItem(_key('friend')) == '1';

  void setFriend(bool value) {
    if (value) {
      _storage.setItem(_key('friend'), '1');
    } else {
      _storage.removeItem(_key('friend'));
    }
  }

  Map<String, dynamic> get _card => {
    'id': etriDemoCollector.id,
    'name': etriDemoCollector.name,
    'title': etriDemoCollector.title,
  };

  Map<String, dynamic>? get friend => isFriend
      ? {
          ..._card,
          'thread': etriDemoCollector.id,
          'published': true,
          'state': 'accepted',
        }
      : null;

  Map<String, dynamic>? get visit {
    final visited = _storage.getItem(_key('visit'));
    if (visited == null) return null;
    return {..._card, 'visited_at': visited, 'available': true};
  }

  Future<void> openDiary(BuildContext context) {
    _storage.setItem(_key('visit'), DateTime.now().toUtc().toIso8601String());
    return openEtriDemoNotebook(
      context,
      guestbook: (_) =>
          GuestbookPage(card: etriDemoCollector, localNotes: guestbook),
    );
  }

  Map<String, dynamic> guestbook(String? value) {
    final key = _key('note');
    if (value != null) {
      if (value.isEmpty) {
        _storage.removeItem(key);
      } else {
        _storage.setItem(key, value);
      }
    }
    final saved = _storage.getItem(key) ?? '';
    return {
      'own_note': saved,
      'entries': [
        if (saved.isNotEmpty) {'name': nickname, 'note': saved, 'own': true},
      ],
    };
  }
}
