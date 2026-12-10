import 'dart:convert';
import 'dart:math' as math;
import 'dart:ui' as ui;

import 'package:flutter/services.dart';
import 'package:web/web.dart' as web;

import '../photo_format.dart';
import 'browser_store.dart';
import 'demo_album.dart';

/// Implements the same repository payloads for the standalone Pages build.
class DemoApi {
  DemoApi._();
  static final instance = DemoApi._();
  final _store = BrowserStore(_seed);
  late final Future<List<DemoData>> _catalog = _loadCatalog();
  final _searches = <String, List<DemoData>>{};

  static const _samples = {
    'pochita': '김입덕',
    'dimoo': '김입덕의 친구',
    'rabbit': '전타쿠',
  };
  static const _sampleImages = {
    'pochita': 'ipduk',
    'dimoo': 'ipduk-friend',
    'rabbit': 'jeontaku',
  };
  static const _peers = {'dimoo': '구름 수집가', 'rabbit': '토끼 우체국'};
  static const _account = {
    'id': 'demo-self',
    'kind': 'member',
    'profile_ready': true,
    'nickname': '시연 수집가',
    'has_avatar': false,
  };

  static DemoData _seed() => {
    'assets': {
      for (final entry in _samples.entries)
        entry.key: _asset(entry.key, entry.value, 'sticker'),
    },
    'pages': {
      'home-note': {
        'items': [
          {
            'id': 'cabinet-rabbit',
            'name': '전타쿠',
            'backendAssetId': 'rabbit',
            'preview': {'__gmAsset': 'rabbit', 'part': 'thumbnail'},
            'finish': 'sticker',
            'x': 22,
            'y': 44,
            'size': 24,
            'rotation': -9,
          },
        ],
      },
      'story:chiikawa': {
        'items': [
          {
            'id': 'sample-rabbit',
            'name': '전타쿠',
            'backendAssetId': 'rabbit',
            'preview': {'__gmAsset': 'rabbit', 'part': 'thumbnail'},
            'finish': 'sticker',
            'x': 50,
            'y': 42,
            'size': 32,
            'rotation': -8,
          },
        ],
        'diaryLayout': [
          {
            'id': 'sample-photozone',
            'source': 'photozone',
            'caption': '첫 굿즈 나들이',
            'tape': 'mint',
            'x': 8,
            'y': 10,
            'size': 40,
            'rotation': -6,
          },
        ],
      },
    },
    'jobs': <String, dynamic>{},
    'trash': <String, dynamic>{},
    'friends': {'rabbit': 'received'},
    'guestbook': <String, dynamic>{},
    'publication': null,
  };

  static DemoData _asset(
    String id,
    String name,
    String kind, [
    DemoData? goods,
  ]) => {
    'id': id,
    'name': name,
    'kind': kind,
    'thumbnail': '/files/$id/sticker.png',
    'metadata': {'goods': ?goods},
  };

  static DemoData _table(DemoData state, String key) =>
      state.putIfAbsent(key, () => <String, dynamic>{}) as DemoData;
  static String _id() => web.window.crypto.randomUUID();
  static String _now() => DateTime.now().toUtc().toIso8601String();

  Future<List<DemoData>> _loadCatalog() async {
    final publicProducts = await rootBundle.loadString(
      'assets/samples/barcodes.json',
    );
    final mockRegistry = await rootBundle.loadString(
      'assets/samples/demo_gs1.json',
    );
    final byCode = <String, DemoData>{
      for (final row in jsonDecode(publicProducts) as List)
        row['code']: <String, dynamic>{...row as DemoData, 'id': row['code']},
      for (final photo in demoAlbum)
        photo['code']!: <String, dynamic>{...photo},
    };
    for (final row in List<DemoData>.from(jsonDecode(mockRegistry))) {
      final code = row['code'] as String;
      byCode[code] = {...?byCode[code], ...row, 'id': code};
    }
    return byCode.values.toList();
  }

  Future<List<DemoData>> catalog() async => List.unmodifiable(await _catalog);

  static DemoData _candidate(DemoData row) => {...row, 'barcode': row['code']};

  Future<DemoData?> _barcode(String code) async {
    final normalized = code.padLeft(14, '0');
    final personal = await _store.read<DemoData?>((state) {
      for (final row in _table(state, 'assets').values) {
        final goods = row['metadata']['goods'];
        if (!_table(state, 'trash').containsKey(row['id']) &&
            goods is DemoData &&
            (goods['barcode'] as String?)?.padLeft(14, '0') == normalized) {
          return goods;
        }
      }
      return null;
    });
    if (personal != null) return {...personal, '_lookup': 'personal'};
    for (final row in await _catalog) {
      if ((row['code'] as String).padLeft(14, '0') == normalized) {
        return {..._candidate(row), '_lookup': 'demo'};
      }
    }
    return null;
  }

  static List<DemoData> get _cards => [
    for (final peer in _peers.entries) {'id': peer.key, 'name': peer.value},
  ];

  static DemoData _peerDiary(DemoData state, String id) => {
    'name': _peers[id],
    'state': _table(state, 'friends')[id] ?? 'available',
    'friendship': id,
    'revision': 'sample-$id',
    'rows': [
      {
        'kind': 'sticker',
        'slot': 0,
        'image_path': '/api/collectors/diaries/$id/image/0',
        'x': 45,
        'y': 36,
        'size': 47,
        'rotation': -6,
        'goods_title': _samples[id],
      },
    ],
  };

  static Map<String, dynamic> _books(DemoData state) => {
    '': _table(state, 'pages')['diary-cover']?['title'] ?? '나의 수집 다이어리',
    for (final entry in _table(state, 'pages').entries)
      if (entry.key.startsWith('book:') && entry.key.endsWith(':cover'))
        entry.key.split(':')[1]: entry.value['title'] as String,
  };

  /// The cover design saved with a diary's cover, like the server's list.
  static String _coverDesign(DemoData state, String book) {
    final cover = _table(
      state,
      'pages',
    )[book.isEmpty ? 'diary-cover' : 'book:$book:cover'];
    final design = cover is Map ? cover['design'] : null;
    return design is String && design.isNotEmpty ? design : 'forest';
  }

  static bool _pageMatches(String key, String book) => book.isEmpty
      ? key == 'story:chiikawa' || key.startsWith('page:')
      : key.startsWith('book:$book:page:');

  static List<DemoData> _browseList(DemoData state) => [
    for (final entry in _table(state, 'browse').entries)
      {
        'id': entry.key,
        'reader_id': 'browse-${entry.key}',
        'name': '시연 수집가',
        'title': entry.value['title'],
        'own': true,
      },
  ];

  static DemoData _shareBook(DemoData state, String book) {
    final title = _books(state)[book];
    if (title == null) throw StateError('다이어리를 찾지 못했어요.');
    final stored = _table(state, 'pages');
    final first = book.isEmpty ? 'story:chiikawa' : 'book:$book:page:1';
    final keys = stored.keys.where((key) => _pageMatches(key, book)).toList()
      ..sort((a, b) {
        final left = int.tryParse(a.split(':').last) ?? 1;
        final right = int.tryParse(b.split(':').last) ?? 1;
        return left.compareTo(right);
      });
    if (!keys.contains(first)) keys.insert(0, first);
    return {
      'title': title,
      'name': '시연 수집가',
      'self': true,
      'pages': [
        for (final key in keys)
          {'page': key, 'document': stored[key] ?? <String, dynamic>{}},
      ],
    };
  }

  Future<dynamic> get(String path) async {
    final uri = Uri.parse(path);
    switch (uri.pathSegments) {
      case ['auth', 'me']:
        return _account;
      case ['api', 'health']:
        return {'status': 'ok', 'storage': 'browser'};
      case ['api', 'diaries']:
        return [];
      case ['api', 'nearby', 'collectors']:
        return _cards;
      case ['api', 'goods', 'barcodes', final code]:
        final item = await _barcode(code);
        return {
          'barcode': code,
          'item': item,
          'lookup_source': item?['_lookup'],
        };
      case ['api', 'goods', 'searches', final id]:
        return {
          'state': 'completed',
          'items': _searches[id] ?? [],
          'sources': [],
        };
    }
    if (uri.pathSegments case [
      'api',
      'collectors',
      'diaries',
      final id,
    ] when _peers.containsKey(id)) {
      return _store.write((state) {
        final visits = _table(state, 'visits');
        visits.remove(id);
        visits[id] = _now();
        return _peerDiary(state, id);
      });
    }
    return _store.read<dynamic>(
      (state) => switch (uri.pathSegments) {
        ['api', 'assets'] => [
          for (final row in _table(state, 'assets').values.toList().reversed)
            if (uri.queryParameters['include_deleted'] == 'true' ||
                !_table(state, 'trash').containsKey(row['id']))
              row,
        ],
        ['api', 'jobs'] => _table(
          state,
          'jobs',
        ).values.toList().reversed.toList(),
        ['api', 'trash'] => [
          for (final id in _table(state, 'trash').keys)
            _table(state, 'assets')[id],
        ],
        ['api', 'notebook', 'books'] => [
          for (final book in _books(state).entries)
            {
              'id': book.key,
              'title': book.value,
              'design': _coverDesign(state, book.key),
            },
        ],
        ['api', 'notebook', 'pages'] => [
          for (final key in _table(state, 'pages').keys)
            if (_pageMatches(key, uri.queryParameters['book'] ?? '')) key,
        ],
        ['api', 'notebook', 'pages', final key] => _table(state, 'pages')[key],
        ['api', 'collectors', 'profiles', 'demo-self'] => {
          'id': 'demo-self',
          'name': _account['nickname'],
          'diaries': _browseList(state),
        },
        ['api', 'collectors', 'browse'] => _browseList(state),
        ['api', 'collectors', 'diaries', final id]
            when id.startsWith('browse-') =>
          _table(state, 'browse')[id.substring(7)] ??
              (throw StateError('공개 다이어리가 없어요.')),
        ['api', 'collectors', 'diaries', final id, 'guestbook']
            when id.startsWith('browse-') =>
          _guestbook(state, id),
        ['api', 'collectors', 'publication'] => {'page': state['publication']},
        ['api', 'collectors', 'visits'] => [
          for (final entry in _table(state, 'visits').entries.toList().reversed)
            {
              'id': entry.key,
              'name': _peers[entry.key],
              'title': '${_peers[entry.key]}의 다이어리',
              'visited_at': entry.value,
              'available': true,
            },
        ],
        ['api', 'collectors', 'guestbook'] => _guestbook(state, 'self'),
        ['api', 'collectors', 'diaries', final id, 'guestbook']
            when _peers.containsKey(id) =>
          _guestbook(state, id),
        ['api', 'collectors', 'friends'] => [
          for (final peer in _cards)
            if (_table(state, 'friends')[peer['id']] != null)
              {
                ...peer,
                'thread': peer['id'],
                'published': true,
                'state': _table(state, 'friends')[peer['id']],
              },
        ],
        _ => throw UnsupportedError(path),
      },
    );
  }

  Future<DemoData?> _goods(DemoData fields) async {
    final code = fields['goods_barcode'] as String?;
    final url = fields['goods_manual_url'] as String?;
    if (url != null) {
      final title = fields['goods_manual_title'] as String? ?? '';
      return {
        'url': url,
        'title': title.isEmpty ? '직접 연결한 굿즈' : title,
        'source': '직접 연결',
        'barcode': ?code,
      };
    }
    if (code != null) {
      final goods = await _barcode(code);
      goods?.remove('_lookup');
      return goods;
    }
    final candidates = _searches[fields['goods_search_id']] ?? [];
    return candidates
        .where((row) => row['id'] == fields['goods_candidate_id'])
        .firstOrNull;
  }

  Future<dynamic> put(String path, DemoData body) async {
    switch (Uri.parse(path).pathSegments) {
      case ['api', 'notebook', 'pages', final key]:
        return _store.write((state) {
          _table(state, 'pages')[key] = body;
          return {'saved': true};
        });
      case ['api', 'goods', 'assets', final id, 'product']:
        final goods = await _goods(body);
        return _store.write((state) {
          final row = _table(state, 'assets')[id] as DemoData;
          final metadata = <String, dynamic>{'goods': ?goods};
          row['metadata'] = metadata;
          return {'metadata': metadata};
        });
      default:
        throw UnsupportedError(path);
    }
  }

  static DemoData _guestbook(DemoData state, String id) {
    final note = _table(state, 'guestbook')[id] as String? ?? '';
    return {
      'own_note': note,
      'entries': [
        if (note.isNotEmpty)
          {
            'author_id': 'demo-self',
            'name': _account['nickname'],
            'note': note,
            'own': true,
          },
      ],
    };
  }

  Future<dynamic> post(String path, DemoData body) {
    final uri = Uri.parse(path);
    if (uri.pathSegments case ['api', 'trash', final id, 'purge']) {
      return _store.write((state) {
        final asset = _table(state, 'assets')[id];
        if (!_table(state, 'trash').containsKey(id) ||
            asset == null ||
            asset['name'] != body['name'] ||
            _samples.containsKey(id)) {
          throw StateError('휴지통 항목과 입력한 이름을 다시 확인해 주세요.');
        }
        _table(state, 'trash').remove(id);
        _table(state, 'assets').remove(id);
        _table(state, 'jobs').remove(id);
        return {'deleted': true};
      }, removeImageId: id);
    }
    return _store.write((state) {
      switch (uri.pathSegments) {
        case ['api', 'assets', final id, 'trash']:
          _table(state, 'trash')[id] = _now();
        case ['api', 'assets', final id, 'rename']:
          final asset = _table(state, 'assets')[id];
          final name = (body['name'] as String? ?? '').trim();
          if (asset == null || _samples.containsKey(id)) {
            throw StateError('이름을 바꿀 수 없는 에셋이에요.');
          }
          if (name.isEmpty || name.length > 60) {
            throw StateError('에셋 이름을 1~60자로 입력해 주세요.');
          }
          asset['name'] = name;
          return {'id': id, 'name': name};
        case ['api', 'trash', final id, 'restore']:
          _table(state, 'trash').remove(id);
        case ['api', 'notebook', 'books']:
          if (_books(state).length >= 25) {
            throw StateError('다이어리는 25권까지 만들 수 있어요.');
          }
          final book = _id().replaceAll('-', '');
          final title = (body['title'] as String).trim();
          _table(state, 'pages')['book:$book:cover'] = {
            'title': title,
            'items': [],
            'diaryLayout': [],
          };
          return {'id': book, 'title': title};
        case ['api', 'notebook', 'pages']:
          final pages = _table(state, 'pages');
          final book = uri.queryParameters['book'] ?? '';
          if (!_books(state).containsKey(book)) {
            throw StateError('다이어리를 찾지 못했어요.');
          }
          var last = 1;
          for (final key in pages.keys.where(
            (key) => _pageMatches(key, book),
          )) {
            final number = int.tryParse(key.split(':').last);
            if (number != null) last = math.max(last, number);
          }
          if (last == 9999) throw StateError('다이어리 장을 더 추가할 수 없어요.');
          final prefix = book.isEmpty ? '' : 'book:$book:';
          final key = '${prefix}page:${last + 1}';
          pages[key] = {'items': [], 'diaryLayout': []};
          return {'key': key};
        case ['api', 'collectors', 'diaries', final id, 'guestbook']
            when _peers.containsKey(id):
          final note = (body['note'] as String).trim();
          final guestbook = _table(state, 'guestbook');
          if (note.isEmpty) {
            guestbook.remove(id);
          } else {
            guestbook[id] = note;
          }
          return _guestbook(state, id);
        case ['api', 'collectors', 'browse']:
          final book = body['book'] as String;
          final demoId = book.isEmpty ? 'local-first' : book;
          _table(state, 'browse')[demoId] = _shareBook(state, book);
          return _browseList(state);
        case ['api', 'collectors', 'browse', final id, 'withdraw']:
          _table(state, 'browse').remove(id);
          return _browseList(state);
        case ['api', 'collectors', 'publication']:
          state['publication'] = body['page'];
        case ['api', 'collectors', 'friends', final id, 'request']:
          _table(state, 'friends')[id] = 'accepted';
          return {'id': id, 'state': 'accepted'};
        case ['api', 'collectors', 'friends', final id, 'respond']:
          if (body['accept'] == true) {
            _table(state, 'friends')[id] = 'accepted';
          } else {
            _table(state, 'friends').remove(id);
          }
        default:
          throw UnsupportedError(path);
      }
      return {'saved': true};
    });
  }

  Future<dynamic> upload(
    String path,
    Uint8List bytes,
    String filename,
    Map<String, String> fields,
  ) async {
    final id = _id();
    if (path == '/api/goods/searches') {
      final query = (fields['query'] ?? '').trim().toLowerCase();
      final rows = await _catalog;
      _searches[id] = [
        if (query.isNotEmpty)
          for (final row
              in rows
                  .where(
                    (row) =>
                        row['title'].toString().toLowerCase().contains(query),
                  )
                  .take(20))
            _candidate(row),
      ];
      if (_searches.length > 50) _searches.remove(_searches.keys.first);
      return {'id': id, 'state': 'completed'};
    }
    final sticker = path == '/api/stickers';
    final preview = path == '/api/stickers/preview';
    if ((sticker || preview) && !isPng(bytes)) {
      throw Exception('스티커는 정지 PNG 사진만 올릴 수 있어요.');
    }
    final image = path == '/api/photos' && isGif(bytes)
        ? bytes
        : await _thumbnail(
            bytes,
            fields['background'] == 'keep' ? null : fields['box'],
            still: sticker || preview,
          );
    if (preview) return {'preview_png': base64Encode(image)};
    if (path == '/api/notebook/files') {
      return _store.write(
        (_) => {'__gmFile': id, 'name': filename, 'type': 'image/png'},
        imageId: id,
        image: image,
      );
    }
    if (path != '/api/stickers' && path != '/api/photos') {
      throw UnsupportedError(path);
    }
    final goods = sticker ? await _goods(fields) : null;
    final asset = _asset(
      id,
      fields['name'] ?? filename,
      sticker ? 'sticker' : 'photo',
      goods,
    );
    return _store.write(
      (state) {
        _table(state, 'assets')[id] = asset;
        if (!sticker) return asset;
        final jobs = _table(state, 'jobs');
        jobs[id] = {
          'id': id,
          'name': asset['name'],
          'state': 'completed',
          'progress': 100,
          'message': '사진 스티커를 저장했어요.',
        };
        if (jobs.length > 30) jobs.remove(jobs.keys.first);
        return {'id': id, 'state': 'queued'};
      },
      imageId: id,
      image: image,
    );
  }

  Future<Uint8List> image(String path) async {
    final id = switch (Uri.parse(path).pathSegments) {
      ['files', final id, 'sticker.png'] => id,
      ['api', 'notebook', 'files', final id] => id,
      ['api', 'collectors', 'diaries', final id, 'image', '0'] => id,
      _ => throw UnsupportedError(path),
    };
    final sample = _samples.containsKey(id);
    final data = sample
        ? (await rootBundle.load(
            'assets/samples/${_sampleImages[id]}.png',
          )).buffer.asUint8List()
        : await _store.image(id);
    if (data == null) throw StateError('이미지를 불러오지 못했어요.');
    return data;
  }

  Future<DemoData> summary() => _store.read(
    (state) => {
      'assets': [
        for (final row in _table(state, 'assets').values)
          {
            ...row as DemoData,
            'trashed': _table(state, 'trash').containsKey(row['id']),
          },
      ],
      'pages': _table(
        state,
        'pages',
      ).keys.where((key) => !key.endsWith('cover')).toList(),
      'friends': _table(state, 'friends').length,
      'guestbook': _table(state, 'guestbook').length,
    },
  );

  static Future<Uint8List> _thumbnail(
    Uint8List bytes,
    String? box, {
    bool still = false,
  }) async {
    const limit = 1024;
    final codec = await ui.instantiateImageCodec(bytes);
    try {
      if (still && codec.frameCount != 1) throw Exception('정지 PNG를 골라 주세요.');
      final original = (await codec.getNextFrame()).image;
      try {
        final bounds = box == null ? [0, 0, 1, 1] : jsonDecode(box) as List;
        final source = ui.Rect.fromLTRB(
          (bounds[0] as num).toDouble() * original.width,
          (bounds[1] as num).toDouble() * original.height,
          (bounds[2] as num).toDouble() * original.width,
          (bounds[3] as num).toDouble() * original.height,
        );
        final scale = math.min(
          1.0,
          limit / math.max(source.width, source.height),
        );
        final width = math.max(1, (source.width * scale).round());
        final height = math.max(1, (source.height * scale).round());
        final recorder = ui.PictureRecorder();
        ui.Canvas(recorder).drawImageRect(
          original,
          source,
          ui.Rect.fromLTWH(0, 0, width.toDouble(), height.toDouble()),
          ui.Paint()..filterQuality = ui.FilterQuality.medium,
        );
        final picture = recorder.endRecording();
        try {
          final cropped = await picture.toImage(width, height);
          try {
            final png = await cropped.toByteData(
              format: ui.ImageByteFormat.png,
            );
            if (png == null) throw StateError('스티커 이미지를 저장하지 못했어요.');
            return png.buffer.asUint8List(png.offsetInBytes, png.lengthInBytes);
          } finally {
            cropped.dispose();
          }
        } finally {
          picture.dispose();
        }
      } finally {
        original.dispose();
      }
    } finally {
      codec.dispose();
    }
  }
}
