import 'package:flutter_test/flutter_test.dart';
import 'package:goodmorning/studio/intro_cards.dart';
import 'package:goodmorning/studio/page_guide.dart';
import 'package:material_ui/material_ui.dart';

void main() {
  testWidgets('a screen guide opens only from the help button', (
    tester,
  ) async {
    await tester.pumpWidget(
      MaterialApp(
        home: Scaffold(
          body: Builder(
            builder: (context) => Column(
              children: [
                GuideTarget(
                  id: 'browse.publish',
                  child: FilledButton(onPressed: () {}, child: const Text('공개')),
                ),
                IconButton(
                  tooltip: '이 화면 안내 보기',
                  onPressed: () => PageGuide.instance.show(context, 'browse'),
                  icon: const Icon(Icons.help_outline),
                ),
              ],
            ),
          ),
        ),
      ),
    );
    await tester.pump(const Duration(seconds: 2));
    expect(find.text('1 / 1'), findsNothing);

    await tester.tap(find.byTooltip('이 화면 안내 보기'));
    await tester.pump();
    expect(find.text('훔쳐보기'), findsOneWidget);
    await tester.tap(find.text('알겠어요'));
    await tester.pump();
    expect(find.text('훔쳐보기'), findsNothing);
  });

  testWidgets('intro cards show progress dots, skip and finish', (
    tester,
  ) async {
    const images = [
      'assets/brand/logo.png',
      'assets/brand/photocard.png',
      'assets/wordmark.png',
    ];
    await tester.pumpWidget(
      const MaterialApp(home: IntroCards(images: images)),
    );
    expect(find.text('1 / 3'), findsOneWidget);
    expect(find.text('가이드 건너뛰기'), findsOneWidget);
    expect(find.text('완료'), findsNothing);

    await tester.tap(find.text('다음'));
    await tester.pumpAndSettle();
    await tester.tap(find.text('다음'));
    await tester.pumpAndSettle();
    expect(find.text('3 / 3'), findsOneWidget);
    expect(find.text('완료'), findsOneWidget);
    expect(find.text('가이드 건너뛰기'), findsNothing);
  });
}
