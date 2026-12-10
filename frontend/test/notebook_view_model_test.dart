import 'package:flutter_test/flutter_test.dart';
import 'package:goodmorning/studio/notebook_model.dart';
import 'package:goodmorning/studio/notebook_view_model.dart';

class _Store implements NotebookStore {
  final saved = <String, NotebookDocument>{};
  final reads = <String>[];
  bool unavailable = false;

  @override
  Future<List<String>> keys() async => saved.keys.toList();

  @override
  Future<NotebookDocument> read(String key) async {
    reads.add(key);
    return saved[key]?.copy() ?? NotebookDocument(key, null);
  }

  @override
  Future<NotebookDocument> append() async {
    final numbers = [
      1,
      for (final key in saved.keys.where((key) => key.startsWith('page:')))
        int.parse(key.split(':').last),
    ]..sort();
    final page = NotebookDocument('page:${numbers.last + 1}', null);
    await write(page);
    return page;
  }

  @override
  Future<void> write(NotebookDocument doc) async {
    if (unavailable) throw StateError('temporary failure');
    saved[doc.key] = doc.copy();
  }
}

void main() {
  test('a failed publication retains the draft for a retry', () async {
    final store = _Store();
    final model = NotebookViewModel(store);
    addTearDown(model.dispose);
    await model.open(firstNotebookPage);
    model.edit();
    model.add({'name': '스티커'});
    store.unavailable = true;
    expect(await model.publish(), isFalse);
    expect(model.document!.items, isEmpty);
    expect(model.draft!.items.single['name'], '스티커');
    store.unavailable = false;
    expect(await model.publish(), isTrue);
    expect(model.draft, isNull);
    expect(store.saved[firstNotebookPage]!.items.single['name'], '스티커');
  });

  test(
    'turning respects ordered saved pages and preserves a cancelled draft',
    () async {
      final store = _Store()
        ..saved['page:10'] = NotebookDocument('page:10', {'future': true})
        ..saved['page:2'] = NotebookDocument('page:2', {'future': 'preserved'});
      final model = NotebookViewModel(store);
      addTearDown(model.dispose);
      await model.open(firstNotebookPage, refreshPages: true);
      expect(model.pages, [firstNotebookPage, 'page:2', 'page:10']);
      expect(await model.turn(1), isTrue);
      model.edit();
      model.add({'name': '추가'});
      expect(await model.turn(1), isFalse);
      model.cancel();
      expect(model.visible!.items, isEmpty);
      expect(model.visible!.data['future'], 'preserved');
      expect(await model.turn(1), isTrue);
      expect(await model.turn(1), isTrue);
      expect(model.document!.key, 'page:11');
      expect(model.editing, isFalse);
      expect(store.saved['page:11']!.items, isEmpty);
    },
  );

  test('neighbouring pages are read for the open spread', () async {
    final store = _Store()
      ..saved[firstNotebookPage] = NotebookDocument(firstNotebookPage, {
        'note': 'first',
      })
      ..saved['page:2'] = NotebookDocument('page:2', {'note': 'second'})
      ..saved['page:3'] = NotebookDocument('page:3', {'note': 'third'});
    final model = NotebookViewModel(store);
    addTearDown(model.dispose);
    await model.open('page:2', refreshPages: true);
    expect(model.atFirstPage, isFalse);
    await Future<void>.delayed(const Duration(milliseconds: 20));
    expect(model.neighbour(-1)!.data['note'], 'first');
    expect(model.neighbour(1)!.data['note'], 'third');
    expect(model.neighbour(-2), isNull);
    expect(await model.turn(-1), isTrue);
    expect(model.atFirstPage, isTrue);
    expect(model.neighbour(-1), isNull);
    model.reset();
    expect(model.neighbour(1), isNull);
  });

  test('only a changed draft counts as unsaved', () async {
    final model = NotebookViewModel(_Store());
    addTearDown(model.dispose);
    await model.open(firstNotebookPage);
    model.edit();
    expect(model.dirty, isFalse);
    model.add({'name': '스티커'});
    expect(model.dirty, isTrue);
    model.cancel();
    expect(model.dirty, isFalse);
    expect(await model.newPage(), isTrue);
    expect(model.editing, isFalse);
    model.edit();
    expect(model.dirty, isFalse);
    model.add({'name': '새 장 스티커'});
    expect(model.dirty, isTrue);
  });

  test(
    'a diary read ahead from the shelf opens without reading again',
    () async {
      final store = _Store()
        ..saved[firstNotebookPage] = NotebookDocument(firstNotebookPage, {
          'items': [
            {'name': '스티커'},
          ],
        })
        ..saved['page:2'] = NotebookDocument('page:2', null);
      final model = NotebookViewModel(store);
      addTearDown(model.dispose);

      final page = await model.prefetch();
      expect(page!.items.single['name'], '스티커');
      expect(store.reads, [firstNotebookPage]);

      expect(await model.open(firstNotebookPage, refreshPages: true), isTrue);
      expect(model.document!.items.single['name'], '스티커');
      expect(model.pages, [firstNotebookPage, 'page:2']);
      expect(
        store.reads.where((key) => key == firstNotebookPage),
        hasLength(1),
      );

      // The next page is read behind the open page, ready for the turn.
      await Future<void>.delayed(Duration.zero);
      expect(model.neighbour(1)?.key, 'page:2');
    },
  );

  test('the pressed sticker comes to the front of its layer', () async {
    final model = NotebookViewModel(_Store());
    addTearDown(model.dispose);
    await model.open(firstNotebookPage);
    model.edit();
    model.add({'name': '뒤'});
    model.add({'name': '앞'});
    model.add({'file': 'photo'}, photo: true);
    expect(model.draft!.items.map((item) => item['name']), ['뒤', '앞']);

    model.select(0);
    expect(model.draft!.items.map((item) => item['name']), ['앞', '뒤']);
    expect(model.selected!['name'], '뒤');
    expect(model.photoSelected, isFalse);
    expect(model.draft!.photos, hasLength(1));
  });

  test('the cover design is saved and kept through a rename', () async {
    final store = _Store();
    final model = NotebookViewModel(store);
    addTearDown(model.dispose);
    expect(model.coverDesign, 'forest');

    await model.saveCover('여름 굿즈', 'berry');
    await model.renameCover('가을 굿즈');
    final saved = store.saved[diaryCoverPage]!.data;
    expect((saved['title'], saved['design']), ('가을 굿즈', 'berry'));

    final reopened = NotebookViewModel(store);
    addTearDown(reopened.dispose);
    await reopened.loadCover();
    expect((reopened.coverTitle, reopened.coverDesign), ('가을 굿즈', 'berry'));
  });
}
