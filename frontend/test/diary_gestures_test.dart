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

      final book = find.byType(BookMotion);
      final bounds = tester.getRect(book);
      await tester.dragFrom(
        Offset(bounds.right - 20, bounds.center.dy),
        const Offset(-170, 0),
      );
      await tester.pumpAndSettle();
      expect(open, isTrue);
      expect(find.byType(DiaryCover), findsNothing);

      await tester.dragFrom(
        Offset(bounds.left + 20, bounds.center.dy),
        const Offset(170, 0),
      );
      await tester.pumpAndSettle();
      expect(open, isFalse);
      expect(find.byType(DiaryCover), findsOneWidget);
    },
  );
}
