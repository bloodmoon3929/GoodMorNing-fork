const firstNotebookPage = 'story:chiikawa';
const cabinetPage = 'home-note';
const diaryCoverPage = 'diary-cover';

class NotebookDocument {
  NotebookDocument(this.key, Map<String, dynamic>? record)
    : data = {
        'items': <Map<String, dynamic>>[],
        'photo': null,
        'diaryLayout': <Map<String, dynamic>>[],
        ...?record,
      };

  final String key;
  final Map<String, dynamic> data;

  List<Map<String, dynamic>> get items => _rows('items');
  List<Map<String, dynamic>> get photos => _rows('diaryLayout');

  Map<String, dynamic> get cabinetStyle =>
      Map<String, dynamic>.from(data['cabinetStyle'] as Map? ?? {});

  String get pageLabel =>
      key == firstNotebookPage ? '1번째 장' : '${key.split(':').last}번째 장';

  List<Map<String, dynamic>> _rows(String field) =>
      (data[field] as List? ?? const [])
          .whereType<Map<String, dynamic>>()
          .toList();

  NotebookDocument copy() => NotebookDocument(key, {
    ...data,
    'items': items.map(Map<String, dynamic>.of).toList(),
    'diaryLayout': photos.map(Map<String, dynamic>.of).toList(),
  });
}

abstract interface class NotebookStore {
  Future<List<String>> keys();
  Future<NotebookDocument> read(String key);
  Future<NotebookDocument> append();
  Future<void> write(NotebookDocument document);
}
