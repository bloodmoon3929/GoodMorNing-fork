import 'dart:typed_data';

import '../api.dart';
import 'notebook_model.dart';

class NotebookRepository implements NotebookStore {
  String bookId = '';

  String storageKey(String key) {
    if (bookId.isEmpty || key == cabinetPage) return key;
    final part = switch (key) {
      firstNotebookPage => 'page:1',
      diaryCoverPage => 'cover',
      _ => key,
    };
    return 'book:$bookId:$part';
  }

  String _localKey(String key) {
    if (bookId.isEmpty) return key;
    final page = key.substring('book:$bookId:'.length);
    return page == 'page:1' ? firstNotebookPage : page;
  }

  String _path(String key) =>
      '/api/notebook/pages/${Uri.encodeComponent(storageKey(key))}';
  String get _pages =>
      '/api/notebook/pages${bookId.isEmpty ? '' : '?book=$bookId'}';

  Future<List<Map<String, dynamic>>> books() async =>
      List<Map<String, dynamic>>.from(await Api.get('/api/notebook/books'));

  Future<String> createBook(String title) async =>
      (await Api.post('/api/notebook/books', {'title': title}))['id'] as String;

  @override
  Future<List<String>> keys() async =>
      List<String>.from(await Api.get(_pages)).map(_localKey).toList();

  @override
  Future<NotebookDocument> read(String key) async {
    final result = await Api.get(_path(key));
    if (result == null && key == cabinetPage && !Api.demo) {
      return NotebookDocument(key, {
        'items': [_sampleSticker(25, 44, 26)],
      });
    }
    if (result != null || key != firstNotebookPage || bookId.isNotEmpty) {
      return NotebookDocument(key, result as Map<String, dynamic>?);
    }
    // Accounts that started on the first Flutter editor may still have
    // their original placements under /api/diaries.
    final results = await Future.wait([
      Api.get('/api/diaries'),
      Api.get('/api/assets?include_deleted=true'),
    ]);
    final legacy = (results[0] as List).firstOrNull as Map?;
    final assets = {for (final row in results[1] as List) row['id']: row};
    final items = <Map<String, dynamic>>[], photos = <Map<String, dynamic>>[];
    for (final placement in legacy?['placements'] as List? ?? []) {
      final asset = assets[placement['asset_id']];
      if (asset == null) continue;
      final row = {
        'id': placement['id'],
        'x': (placement['x'] as num? ?? .2) * 100,
        'y': (placement['y'] as num? ?? .2) * 100,
        'size': (placement['size'] as num? ?? .2) * 100,
        'rotation': placement['rotation'],
      };
      final ref = {'__gmAsset': asset['id'], 'part': 'thumbnail'};
      if (asset['kind'] == 'photo') {
        photos.add({
          ...row,
          'file': ref,
          'caption': asset['name'],
          'tape': 'kraft',
        });
      } else {
        items.add({...row, ...sticker(asset as Map<String, dynamic>)});
      }
    }
    if (items.isEmpty && photos.isEmpty && !Api.demo) {
      return NotebookDocument(key, {
        'items': [_sampleSticker(52, 44, 32)],
        'diaryLayout': [samplePolaroid],
        'diaryLayoutVersion': 2,
      });
    }
    return NotebookDocument(key, {
      'items': items,
      'diaryLayout': photos,
      'diaryLayoutVersion': 2,
    });
  }

  /// The example snapshot taped onto a new collector's first page.
  static const samplePolaroid = {
    'id': 'sample-photozone',
    'source': 'photozone',
    'caption': '첫 굿즈 나들이',
    'tape': 'mint',
    'x': 8,
    'y': 10,
    'size': 40,
    'rotation': -6,
  };

  static Map<String, dynamic> _sampleSticker(int x, int y, int size) => {
    ...sticker({'id': '2026_11_24_08_16', 'name': '전타쿠'}),
    'id': 'sample-rabbit',
    'x': x,
    'y': y,
    'size': size,
    'rotation': -8,
  };

  @override
  Future<NotebookDocument> append() async {
    final result = await Api.post(_pages);
    return NotebookDocument(_localKey(result['key'] as String), null);
  }

  @override
  Future<void> write(NotebookDocument document) async {
    final book = bookId;
    await Api.put(_path(document.key), document.data);
    // A published diary page also updates where friends or the radar see it.
    final page = document.key != cabinetPage && document.key != diaryCoverPage;
    if (page && !Api.demo && Api.token.startsWith('member.')) {
      Api.post('/api/collectors/sharing/refresh', {'book': book}).ignore();
    }
  }

  Future<Map<String, dynamic>> uploadPhoto(
    Uint8List bytes,
    String name,
  ) async => Map<String, dynamic>.from(
    await Api.upload(
      '/api/notebook/files',
      bytes,
      name,
      {},
      fileField: 'attachment',
    ),
  );

  Future<Map<String, dynamic>> uploadPolaroid(
    Uint8List bytes,
    String name,
  ) async => Map<String, dynamic>.from(
    await Api.upload('/api/photos', bytes, name, {'name': '폴라로이드'}),
  );

  /// A polaroid placement for a photo asset, tilted a little like a real
  /// snapshot taped into a scrapbook.
  static Map<String, dynamic> polaroid(Map<String, dynamic> asset) {
    final seed = asset['id'].toString().codeUnits.fold(0, (a, b) => a + b);
    return {
      'file': {'__gmAsset': asset['id'], 'part': 'thumbnail'},
      'caption': '',
      'tape': const ['kraft', 'mint', 'rose', 'sky-ticket'][seed % 4],
      'rotation': (seed % 11) - 5,
    };
  }

  static Map<String, dynamic> sticker(Map<String, dynamic> asset) {
    final id = asset['id'];
    final goods = asset['metadata']?['goods'];
    return {
      'name': asset['name'],
      'backendAssetId': id,
      'sourceId': id,
      'finish': 'sticker',
      'file': {'__gmAsset': id, 'part': 'model'},
      'preview': {'__gmAsset': id, 'part': 'thumbnail'},
      if (goods is Map) ...{'goods': goods, 'url': goods['url']},
    };
  }

  static String? thumbnailPath(Object? ref) {
    if (ref is! Map) return null;
    final file = ref['__gmFile'];
    if (file is String) {
      return '/api/notebook/files/${Uri.encodeComponent(file)}';
    }
    final asset = ref['__gmAsset'];
    if (asset is String) {
      return '/files/${Uri.encodeComponent(asset)}/sticker.png';
    }
    return null;
  }
}
