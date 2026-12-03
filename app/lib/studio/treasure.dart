/// Grouping for the treasure box (내 보물함): kind tabs, a category guessed
/// from the sticker name and linked goods title, and sort orders.
library;

const treasureCategories = [
  '전체',
  '인형',
  '키링',
  '피규어',
  '포토카드',
  '아크릴',
  '뱃지',
  '문구',
  '기타',
];

const _keywords = {
  '인형': ['인형', '봉제', '누이', 'plush', 'ぬいぐるみ', '마스코트', 'mascot'],
  '키링': ['키링', '키홀더', '키체인', 'keychain', 'key ring', 'キーホルダー', '스트랩'],
  '피규어': [
    '피규어',
    'figure',
    'figma',
    '넨도',
    'nendoroid',
    '가샤',
    '가챠',
    'gashapon',
    'ガシャ',
  ],
  '포토카드': ['포카', '포토카드', 'photocard', 'photo card', '트레카', '카드'],
  '아크릴': ['아크릴', 'acrylic', 'アクリル', '아크스탠드', '스탠드'],
  '뱃지': ['뱃지', '배지', 'badge', '캔뱃지', '缶バッジ', '버튼'],
  '문구': ['스티커', '노트', '파일', '메모', '펜', '마스킹', '문구', '엽서', 'sticker', 'note'],
};

/// Best-effort category from the asset name and its linked goods title.
String treasureCategory(Map<String, dynamic> asset) {
  final goods = asset['metadata'] is Map ? asset['metadata']['goods'] : null;
  final text = [
    asset['name'],
    if (goods is Map) goods['title'],
  ].whereType<String>().join(' ').toLowerCase();
  for (final entry in _keywords.entries) {
    if (entry.value.any((word) => text.contains(word.toLowerCase()))) {
      return entry.key;
    }
  }
  return '기타';
}

enum TreasureSort {
  newest('최신순'),
  oldest('오래된순'),
  name('이름순');

  const TreasureSort(this.label);
  final String label;
}

List<Map<String, dynamic>> sortTreasures(
  Iterable<Map<String, dynamic>> assets,
  TreasureSort sort,
) {
  final list = assets.toList();
  int created(Map<String, dynamic> a, Map<String, dynamic> b) =>
      (a['created'] ?? '').toString().compareTo(
        (b['created'] ?? '').toString(),
      );
  switch (sort) {
    case TreasureSort.newest:
      list.sort((a, b) => created(b, a));
    case TreasureSort.oldest:
      list.sort(created);
    case TreasureSort.name:
      list.sort((a, b) => a['name'].toString().compareTo(b['name'].toString()));
  }
  return list;
}
