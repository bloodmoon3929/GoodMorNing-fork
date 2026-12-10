import 'package:material_ui/material_ui.dart';

import 'package:web/web.dart' as web;

import '../api.dart';
import '../collectors/collector_records.dart';
import '../collectors/collector_screens.dart';
import 'demo_api.dart';

class DemoDataPage extends StatefulWidget {
  const DemoDataPage({super.key, this.catalog = false, this.community = false});

  final bool catalog, community;

  @override
  State<DemoDataPage> createState() => _DemoDataPageState();
}

class _DemoDataPageState extends State<DemoDataPage> {
  late final Future<Map<String, dynamic>> _data = DemoApi.instance.summary();
  late final Future<List<Map<String, dynamic>>> _catalog = DemoApi.instance
      .catalog();
  String _filter = '';

  @override
  Widget build(BuildContext context) => Scaffold(
    appBar: AppBar(title: Text(widget.catalog ? '시연 상품 목록' : '이 브라우저의 시연 저장소')),
    body: Center(
      child: ConstrainedBox(
        constraints: const BoxConstraints(maxWidth: 780),
        child: ListView(
          padding: const EdgeInsets.all(24),
          children: [
            const Text('시연용 · 이 브라우저에만 저장돼요. 브라우저의 사이트 데이터를 지우면 작업 기록도 삭제돼요.'),
            const SizedBox(height: 16),
            Wrap(
              spacing: 12,
              children: [
                TextButton(
                  onPressed: () => Navigator.canPop(context)
                      ? Navigator.pop(context)
                      : web.window.location.assign(
                          Uri.base
                              .replace(
                                queryParameters: Api.localEvaluation
                                    ? {'mode': 'local'}
                                    : {},
                              )
                              .toString(),
                        ),
                  child: const Text('앱으로 돌아가기'),
                ),
                if (widget.community) ...[
                  TextButton(
                    onPressed: () => openCollectorFriends(context),
                    child: const Text('친구 목록'),
                  ),
                  TextButton(
                    onPressed: () => Navigator.push(
                      context,
                      MaterialPageRoute<void>(
                        settings: const RouteSettings(name: 'diary_visits'),
                        builder: (_) => DiaryVisitsPage(),
                      ),
                    ),
                    child: const Text('방문한 다이어리'),
                  ),
                  TextButton(
                    onPressed: () => Navigator.push(
                      context,
                      MaterialPageRoute<void>(
                        settings: const RouteSettings(name: 'own_guestbook'),
                        builder: (_) => const GuestbookPage(),
                      ),
                    ),
                    child: const Text('내 방명록'),
                  ),
                ],
                if (!widget.catalog)
                  TextButton(
                    onPressed: () => Navigator.push(
                      context,
                      MaterialPageRoute(
                        builder: (_) => const DemoDataPage(catalog: true),
                      ),
                    ),
                    child: const Text('시연 상품 목록 보기'),
                  ),
              ],
            ),
            if (widget.catalog) ...[
              TextField(
                onChanged: (value) =>
                    setState(() => _filter = value.trim().toLowerCase()),
                decoration: const InputDecoration(
                  labelText: '상품명 또는 바코드',
                  prefixIcon: Icon(Icons.search),
                ),
              ),
              FutureBuilder(
                future: _catalog,
                builder: (_, snapshot) {
                  if (snapshot.hasError) return const Text('상품 목록을 불러오지 못했어요.');
                  if (!snapshot.hasData) return const LinearProgressIndicator();
                  final rows = snapshot.data!
                      .where(
                        (row) => '${row['title']} ${row['code']}'
                            .toLowerCase()
                            .contains(_filter),
                      )
                      .toList();
                  if (rows.isEmpty) {
                    return const ListTile(title: Text('일치하는 상품이 없어요.'));
                  }
                  return Column(
                    children: [
                      for (final row in rows)
                        ListTile(
                          title: Text(row['title']),
                          subtitle: Text(
                            [
                              row['code'],
                              row['source'],
                              if (row['company'] != null) row['company'],
                            ].join(' · '),
                          ),
                          leading: row['product_image_asset'] is String
                              ? Image.asset(
                                  row['product_image_asset'],
                                  width: 48,
                                  fit: BoxFit.contain,
                                )
                              : null,
                          trailing: row['url'] is String
                              ? PopupMenuButton<String>(
                                  tooltip: '상품 출처와 조회 링크',
                                  onSelected: (url) => web.window.open(
                                    url,
                                    '_blank',
                                    'noopener,noreferrer',
                                  ),
                                  itemBuilder: (_) => [
                                    PopupMenuItem(
                                      value: row['url'] as String,
                                      child: const Text('공식 상품 출처'),
                                    ),
                                    if (row['reference']
                                        case final String reference)
                                      PopupMenuItem(
                                        value: reference,
                                        child: const Text(
                                          'Verified by GS1에서 확인',
                                        ),
                                      ),
                                  ],
                                )
                              : null,
                        ),
                    ],
                  );
                },
              ),
            ] else
              FutureBuilder(
                future: _data,
                builder: (_, snapshot) {
                  if (snapshot.hasError) {
                    return const Text('브라우저 저장소를 읽지 못했어요.');
                  }
                  if (!snapshot.hasData) return const LinearProgressIndicator();
                  final data = snapshot.data!;
                  return Column(
                    crossAxisAlignment: CrossAxisAlignment.start,
                    children: [
                      Text(
                        '보물함 ${data['assets'].length}개 · 저장한 문서 ${data['pages'].length}개',
                      ),
                      Text(
                        '친구 관계 ${data['friends']}건 · 방명록 인사 ${data['guestbook']}개',
                      ),
                      Text(
                        '휴지통 ${(data['assets'] as List).where((asset) => asset['trashed'] == true).length}개',
                      ),
                      const Divider(),
                      for (final asset in data['assets'] as List)
                        ListTile(
                          title: Text(asset['name']),
                          subtitle: Text(
                            [
                              if (asset['trashed'] == true) '휴지통',
                              if (asset['metadata']['goods']?['title']
                                  case final String title)
                                title,
                              if (asset['metadata']['goods']?['barcode']
                                  case final String code)
                                code,
                            ].join(' · '),
                          ),
                        ),
                    ],
                  );
                },
              ),
          ],
        ),
      ),
    ),
  );
}
