import '../studio/study_session.dart';
import '../api.dart';

class CollectorCard {
  const CollectorCard(this.id, this.name, [this.title, this.browseReaderId]);
  factory CollectorCard.fromJson(Map row) => CollectorCard(
    row['id'],
    row['name'],
    row['title'] as String?,
    row['reader_id'] as String?,
  );

  final String id, name;
  final String? title, browseReaderId;
  String get readerId => browseReaderId ?? id;
}

class CollectorRepository {
  const CollectorRepository();

  Future<List<CollectorCard>> nearby() async {
    final rows =
        await Api.get('/api/nearby/collectors', allowMissing: true) as List?;
    return (rows ?? const [])
        .map((row) => CollectorCard.fromJson(row as Map))
        .toList();
  }

  Future<List<({CollectorCard card, bool own})>> browse() async =>
      _browseCards(await Api.get('/api/collectors/browse'));

  Future<List<({CollectorCard card, bool own})>> publishBrowse(
    String book,
  ) async =>
      _browseCards(await Api.post('/api/collectors/browse', {'book': book}));

  Future<List<({CollectorCard card, bool own})>> withdrawBrowse(
    CollectorCard card,
  ) async => _browseCards(
    await Api.post(
      '/api/collectors/browse/${card.readerId.substring('browse-'.length)}/withdraw',
    ),
  );

  List<({CollectorCard card, bool own})> _browseCards(dynamic rows) => [
    for (final row in rows as List)
      (card: CollectorCard.fromJson(row as Map), own: row['own'] == true),
  ];

  /// My diaries with whether friends and nearby collectors may see each:
  /// `[{book, title, friends, radar}]`.
  Future<List<Map<String, dynamic>>> sharing() async =>
      List<Map<String, dynamic>>.from(await Api.get('/api/collectors/sharing'));

  /// Shows one diary to friends and/or on the radar, or hides it.
  Future<List<Map<String, dynamic>>> share(
    String book, {
    required bool friends,
    required bool radar,
  }) async => List<Map<String, dynamic>>.from(
    await Api.post('/api/collectors/sharing', {
      'book': book,
      'friends': friends,
      'radar': radar,
    }),
  );

  /// After a page is published, refreshes that diary where it is shown.
  Future<void> refreshSharing(String book) async {
    await Api.post('/api/collectors/sharing/refresh', {'book': book});
  }

  Future<String?> publishedPage() async =>
      (await Api.get('/api/collectors/publication'))['page'] as String?;

  Future<void> publish(String? page) async {
    await Api.post('/api/collectors/publication', {'page': page});
  }

  Future<Map<String, dynamic>> diary(CollectorCard card) async =>
      Map<String, dynamic>.from(
        await Api.get('/api/collectors/diaries/${card.readerId}'),
      );

  Future<Map<String, dynamic>> requestFriend(CollectorCard card) async {
    StudySession.instance.action('friend_request');
    return Map<String, dynamic>.from(
      await Api.post('/api/collectors/friends/${card.readerId}/request'),
    );
  }

  Future<Map<String, dynamic>> profile(String publicId) async =>
      Map<String, dynamic>.from(
        await Api.get('/api/collectors/profiles/$publicId'),
      );

  Future<List<Map<String, dynamic>>> friends() async =>
      List<Map<String, dynamic>>.from(await Api.get('/api/collectors/friends'));

  Future<void> respond(String thread, bool accept) async {
    StudySession.instance.action(
      accept ? 'friend_accept' : 'friend_remove_or_decline',
    );
    await Api.post('/api/collectors/friends/$thread/respond', {
      'accept': accept,
    });
  }
}
