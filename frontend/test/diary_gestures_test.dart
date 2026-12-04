import 'package:material_ui/material_ui.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:goodmorning/studio/book_motion.dart';
import 'package:goodmorning/studio/notebook_model.dart';
import 'package:goodmorning/studio/studio_art.dart';

void main() {
  testWidgets(
    'the title edits and dragging the edges opens and closes the cover',
    (tester) async {
      var open = false;
      var renames = 0;
      await tester.pumpWidget(
        MaterialApp(
          home: Scaffold(
            body: Center(
              child: SizedBox(
                width: 280,
                height: 400,
                child: StatefulBuilder(
                  builder: (context, setState) => BookMotion(
                    document: NotebookDocument(firstNotebookPage, null),
                    title: '테스트 다이어리',
                    open: open,
                    onRename: () => renames++,
                    onOpen: () async {
                      setState(() => open = true);
                      return true;
                    },
                    onClose: () => setState(() => open = false),
                    atFirstPage: true,
                    onTurn: (_) async => false,
                    canTurn: (_) => false,
                  ),
                ),
              ),
            ),
          ),
        ),
      );

      await tester.tap(find.text('테스트 다이어리'));
      expect(renames, 1);
      expect(open, isFalse);

      final semantics = tester.ensureSemantics();
      await tester.drag(
        find.bySemanticsLabel('오른쪽 모서리, 다이어리 펼치기'),
        const Offset(-170, 0),
      );
      await tester.pumpAndSettle();
      expect(open, isTrue);
      expect(find.byType(DiaryCover), findsNothing);

      await tester.drag(
        find.bySemanticsLabel('왼쪽 모서리, 표지 닫기'),
        const Offset(170, 0),
      );
      await tester.pumpAndSettle();
      expect(open, isFalse);
      expect(find.byType(DiaryCover), findsOneWidget);
      semantics.dispose();
    },
  );
  testWidgets('opening in the reader shows the cover lining before settling', (
    tester,
  ) async {
    await tester.pumpWidget(
      MaterialApp(
        home: Scaffold(
          body: Center(
            child: SizedBox(
              width: 700,
              height: 470,
              child: BookMotion(
                document: NotebookDocument(firstNotebookPage, null),
                open: true,
                atFirstPage: true,
                openingPermission: Future.value(false),
                onOpen: () async => true,
                onTurn: (_) async => false,
                canTurn: (_) => false,
              ),
            ),
          ),
        ),
      ),
    );

    expect(find.byType(DiaryCover), findsOneWidget);
    await tester.pump();
    await tester.pump(const Duration(milliseconds: 430));
    expect(find.byType(DiaryCover), findsNothing);
    expect(find.byType(DiaryCoverLining), findsOneWidget);
    await tester.pumpAndSettle();
    expect(find.byType(DiaryCoverLining), findsOneWidget);
  });
}
