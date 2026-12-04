import 'dart:async';
import 'dart:convert';
import 'dart:js_interop';
import 'dart:typed_data';

import 'package:web/web.dart' as web;

typedef DemoData = Map<String, dynamic>;

/// Keeps metadata and images in the same atomic IndexedDB transaction.
class BrowserStore {
  BrowserStore(this.seed);
  final DemoData Function() seed;
  Future<web.IDBDatabase>? _database;

  Future<web.IDBDatabase> _open() async {
    final ready = Completer<web.IDBDatabase>();
    final request = web.window.indexedDB.open('goodmorning-pages-demo', 1);
    request.onupgradeneeded = ((web.Event _) {
      (request.result as web.IDBDatabase).createObjectStore('collection');
    }).toJS;
    request.onsuccess = ((web.Event _) {
      final database = request.result as web.IDBDatabase;
      database.onversionchange = ((web.Event _) {
        database.close();
        _database = null;
      }).toJS;
      ready.complete(database);
    }).toJS;
    request.onerror = ((web.Event _) {
      ready.completeError(Exception('브라우저 저장소를 열지 못했어요.'));
    }).toJS;
    return ready.future;
  }

  Future<T> _transaction<T>(
    bool write,
    void Function(web.IDBObjectStore, void Function(T)) run,
  ) async {
    final database = await (_database ??= _open());
    final result = Completer<T>();
    final transaction = database.transaction(
      'collection'.toJS,
      write ? 'readwrite' : 'readonly',
    );
    late T value;
    void abort(Object error, StackTrace stack) {
      result.completeError(error, stack);
      transaction.abort();
    }

    transaction.oncomplete = ((web.Event _) => result.complete(value)).toJS;
    transaction.onabort = ((web.Event _) {
      if (!result.isCompleted) {
        result.completeError(Exception('브라우저 저장에 실패했어요. 저장 공간과 설정을 확인해 주세요.'));
      }
    }).toJS;

    // IndexedDB keeps writes active only while a request event is executing.
    try {
      run(transaction.objectStore('collection'), (next) => value = next);
    } catch (error, stack) {
      abort(error, stack);
    }
    return result.future;
  }

  Future<T> _state<T>(
    T Function(DemoData) action, {
    required bool write,
    String? imageId,
    Uint8List? image,
    String? removeImageId,
  }) => _transaction(write, (store, complete) {
    final request = store.get('state'.toJS);
    request.onsuccess = ((web.Event _) {
      try {
        final raw = request.result;
        final state = raw == null
            ? seed()
            : jsonDecode((raw as JSString).toDart) as DemoData;
        final value = action(state);
        if (write) {
          store.put(jsonEncode(state).toJS, 'state'.toJS);
          if (removeImageId != null) store.delete('image/$removeImageId'.toJS);
          if (imageId != null && image != null) {
            store.put(image.toJS, 'image/$imageId'.toJS);
          }
        }
        complete(value);
      } catch (_) {
        store.transaction.abort();
      }
    }).toJS;
  });

  Future<T> read<T>(T Function(DemoData) action) =>
      _state(action, write: false);

  Future<T> write<T>(
    T Function(DemoData) action, {
    String? imageId,
    Uint8List? image,
    String? removeImageId,
  }) => _state(
    action,
    write: true,
    imageId: imageId,
    image: image,
    removeImageId: removeImageId,
  );

  Future<Uint8List?> image(String id) => _transaction(false, (store, complete) {
    final request = store.get('image/$id'.toJS);
    request.onsuccess = ((web.Event _) {
      complete((request.result as JSUint8Array?)?.toDart);
    }).toJS;
  });
}
