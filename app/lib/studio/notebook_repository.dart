import 'dart:convert';
import 'dart:typed_data';

import 'package:http/http.dart' as http;

import '../api.dart';
import 'notebook_model.dart';

class NotebookRepository implements NotebookStore {
  String _path(String key) => '/api/notebook/pages/${Uri.encodeComponent(key)}';

  @override
  Future<List<String>> keys() async =>
      List<String>.from(await Api.get('/api/notebook/pages'));

  @override
  Future<NotebookDocument> read(String key) async {
    final result = await Api.get(_path(key));
    if (result != null || key != firstNotebookPage) {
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
    if (items.isEmpty && photos.isEmpty) return NotebookDocument(key, null);
    return NotebookDocument(key, {
      'items': items,
      'diaryLayout': photos,
      'diaryLayoutVersion': 2,
    });
  }

  @override
  Future<void> write(NotebookDocument document) async {
    Api.check(
      await http
          .put(
            Api.uri(_path(document.key)),
            headers: {...Api.headers, 'Content-Type': 'application/json'},
            body: jsonEncode(document.data),
          )
          .timeout(const Duration(seconds: 20)),
    );
  }

  Future<Map<String, dynamic>> uploadPhoto(Uint8List bytes, String name) async {
    final request =
        http.MultipartRequest('POST', Api.uri('/api/notebook/files'))
          ..headers.addAll(Api.headers)
          ..files.add(
            http.MultipartFile.fromBytes('attachment', bytes, filename: name),
          );
    return Map<String, dynamic>.from(
      Api.check(
            await http.Response.fromStream(
              await request.send(),
            ).timeout(const Duration(seconds: 60)),
          )
          as Map,
    );
  }

  /// Saves a photo to the treasure box as a polaroid asset.
  Future<Map<String, dynamic>> uploadPolaroid(
    Uint8List bytes,
    String name,
  ) async {
    final request = http.MultipartRequest('POST', Api.uri('/api/photos'))
      ..headers.addAll(Api.headers)
      ..fields['name'] = '폴라로이드'
      ..files.add(http.MultipartFile.fromBytes('photo', bytes, filename: name));
    return Map<String, dynamic>.from(
      Api.check(
            await http.Response.fromStream(
              await request.send(),
            ).timeout(const Duration(seconds: 60)),
          )
          as Map,
    );
  }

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
