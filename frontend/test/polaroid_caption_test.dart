import 'package:flutter_test/flutter_test.dart';
import 'package:goodmorning/studio/notebook_screen.dart';

void main() {
  bool fits(String text) =>
      polaroidCaptionWidth(text) <= polaroidCaptionLimit + 1e-6;

  test('a polaroid memo takes 9 Hangul or 14 Latin characters', () {
    expect(fits('가나다라마바사아자'), isTrue);
    expect(fits('가나다라마바사아자차'), isFalse);
    expect(fits('abcdefghijklmn'), isTrue);
    expect(fits('abcdefghijklmno'), isFalse);
    // Mixed text counts in proportion: 7 Hangul + 3 Latin still fits.
    expect(fits('가나다라마바사abc'), isTrue);
    expect(fits('가나다라마바사아abc'), isFalse);
  });
}
