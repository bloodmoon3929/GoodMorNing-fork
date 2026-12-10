import 'package:flutter_test/flutter_test.dart';
import 'package:goodmorning/studio/page_guide.dart';
import 'package:material_ui/material_ui.dart';
import 'package:web/web.dart' as web;

Widget _screen(String page) => MaterialApp(
  home: Scaffold(
    body: GuideTrigger(
      page: page,
      child: Center(
        child: GuideTarget(
          id: 'browse.publish',
          child: FilledButton(onPressed: () {}, child: const Text('공개')),
        ),
      ),
    ),
  ),
);

void main() {
  setUp(() => web.window.localStorage.removeItem('gm-guide-seen-v1'));

  testWidgets('a screen explains itself once, on the first visit', (
    tester,
  ) async {
    await tester.pumpWidget(_screen('browse'));
    await tester.pump(const Duration(seconds: 1));
    expect(find.text('훔쳐보기'), findsOneWidget);
    expect(find.text('1 / 1'), findsOneWidget);

    await tester.tap(find.text('알겠어요'));
    await tester.pump();
    expect(find.text('훔쳐보기'), findsNothing);

    // Coming back to the same screen does not show it again.
    await tester.pumpWidget(const SizedBox());
    await tester.pumpWidget(_screen('browse'));
    await tester.pump(const Duration(seconds: 1));
    expect(find.text('1 / 1'), findsNothing);
  });

  testWidgets('each screen has its own guide', (tester) async {
    await tester.pumpWidget(_screen('browse'));
    await tester.pump(const Duration(seconds: 1));
    await tester.tap(find.text('알겠어요'));
    await tester.pump();

    await tester.pumpWidget(_screen('treasure'));
    await tester.pump(const Duration(seconds: 1));
    expect(find.text('1 / 2'), findsOneWidget);
    await tester.tap(find.text('건너뛰기'));
    await tester.pump();
    expect(find.text('1 / 2'), findsNothing);
  });
}
