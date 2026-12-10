import 'studio/study_session.dart';
import 'dart:convert';
import 'dart:js_interop';
import 'dart:typed_data';
import 'package:material_ui/material_ui.dart';
import 'package:web/web.dart' as web;
import 'api.dart';
import 'demo/demo_album.dart';

@JS('readGoodmorningBarcode')
external JSPromise<JSString?> _readBarcode();

@JS('readGoodmorningPackageText')
external JSPromise<JSString?> _readPackageText();

const goodsGuidance =
    '찾는 굿즈가 없다면 아직 검색 목록에 없거나 사진에서 특징이 잘 보이지 않았을 수 있어요. '
    '더 정확하게 찾고 스티커를 만들 수 있도록 밝은 곳에서 굿즈가 화면에 크게 나오게 선명하게 찍어 주세요. '
    '상품명·캐릭터명을 함께 입력하거나 상품 링크를 직접 연결할 수도 있어요.';

class ProductPhotoLink extends StatelessWidget {
  final Object? imageUrl;
  const ProductPhotoLink(this.imageUrl, {super.key});

  @override
  Widget build(BuildContext context) {
    final uri = _productPhotoUri(imageUrl);
    if (uri == null) return const SizedBox.shrink();
    return TextButton.icon(
      icon: const Icon(Icons.photo_outlined, size: 16),
      label: const Text('상품 사진 보기'),
      onPressed: () =>
          web.window.open(uri.toString(), '_blank', 'noopener,noreferrer'),
    );
  }
}

Uri? _productPhotoUri(Object? value) {
  final uri = value is String ? Uri.tryParse(value) : null;
  if (uri == null ||
      uri.scheme != 'https' ||
      uri.host.isEmpty ||
      uri.userInfo.isNotEmpty) {
    return null;
  }
  return uri;
}

class GoodsMatchDialog extends StatefulWidget {
  final Map<String, dynamic> draft;
  final bool relink;
  const GoodsMatchDialog({super.key, required this.draft, this.relink = false});
  @override
  State<GoodsMatchDialog> createState() => _GoodsMatchDialogState();
}

class _GoodsMatchDialogState extends State<GoodsMatchDialog> {
  late final TextEditingController query;
  final manualUrl = TextEditingController(),
      manualTitle = TextEditingController(),
      barcodeText = TextEditingController();
  bool busy = false, finished = false;
  bool barcodeBusy = false, readingText = false;
  bool barcodeLookupUnavailable = false;
  int generation = 0;
  String? searchId, selected, error, linkError;
  String? barcodeCode, barcodeError;
  String? barcodeConfirmationId, barcodeLookupSource, externalLookup;
  Map<String, dynamic>? barcodeItem;
  List<Map<String, dynamic>> items = [], sources = [];
  String status = '';
  @override
  void initState() {
    super.initState();
    final name = widget.draft['name'] as String;
    final filename = widget.draft['filename'] as String;
    query = TextEditingController(
      text: name == filename.split('.').first ? '' : name,
    );
    if (widget.draft['demo_barcode'] case final String digits) {
      barcodeText.text = digits;
      WidgetsBinding.instance.addPostFrameCallback((_) {
        if (mounted) findBarcode();
      });
    }
  }

  @override
  void dispose() {
    generation++;
    query.dispose();
    manualUrl.dispose();
    manualTitle.dispose();
    barcodeText.dispose();
    super.dispose();
  }

  Future<void> search() async {
    StudySession.instance.action('goods_photo_search');
    if (busy || readingText) return;
    final token = ++generation;
    setState(() {
      busy = true;
      error = null;
      selected = null;
      items = [];
      sources = [];
      searchId = null;
      status = Api.demo
          ? '시연 상품 목록에서 이름을 찾아요.'
          : '저장된 상품과 판매처 후보를 찾아 사진을 비교하고 있어요. 처음에는 조금 걸릴 수 있어요.';
    });
    try {
      final fields = Map<String, String>.from(widget.draft['fields']);
      final result = await Api.upload(
        '/api/goods/searches',
        widget.draft['photo'] as Uint8List,
        widget.draft['filename'],
        {
          'query': query.text.trim(),
          'box': fields['background'] == 'keep'
              ? '[0,0,1,1]'
              : (fields['box'] ?? '[0,0,1,1]'),
        },
      );
      if (!mounted || token != generation) return;
      searchId = result['id'];
      for (var i = 0; i < 160; i++) {
        if (!Api.demo) await Future<void>.delayed(const Duration(seconds: 2));
        if (!mounted || token != generation) return;
        final response = await Api.get('/api/goods/searches/$searchId');
        if (!mounted || token != generation) return;
        if (response['state'] == 'failed') {
          StudySession.instance.result(
            'goods_search',
            false,
            reason: 'search_failed',
          );
          throw Exception(response['message']);
        }
        if (response['state'] == 'completed') {
          StudySession.instance.result('goods_search', true);
          setState(() {
            items = List<Map<String, dynamic>>.from(response['items'] ?? []);
            sources = List<Map<String, dynamic>>.from(
              response['sources'] ?? [],
            );
            busy = false;
            status = items.isEmpty
                ? '이번 검색에서 후보를 찾지 못했어요.'
                : '내가 찍은 굿즈와 같은 상품을 골라 주세요. 비슷한 디자인이나 다른 옵션일 수 있으니 확인해 주세요.';
          });
          return;
        }
      }
      throw Exception('검색이 오래 걸리고 있어요. 잠시 후 다시 시도해 주세요.');
    } catch (e) {
      if (mounted && token == generation) {
        setState(() {
          busy = false;
          status = '지금은 추천을 불러오지 못했어요. 링크를 직접 연결하거나 연결 없이 만들 수 있어요.';
          error = e.toString().replaceFirst('Exception: ', '');
        });
      }
    }
  }

  Future<void> findBarcode({bool scan = false}) async {
    StudySession.instance.action(scan ? 'barcode_scan' : 'barcode_search');
    if (barcodeBusy || readingText) return;
    setState(() {
      barcodeBusy = true;
      barcodeError = null;
    });
    var readingPhoto = scan;
    try {
      if (scan) {
        final digits = (await _readBarcode().toDart)?.toDart;
        if (!mounted || digits == null) return;
        barcodeText.text = digits;
        readingPhoto = false;
      }
      setState(() {
        if (barcodeCode != null || barcodeLookupUnavailable) {
          manualUrl.clear();
          manualTitle.clear();
        }
        barcodeCode = null;
        barcodeItem = null;
        barcodeConfirmationId = null;
        barcodeLookupSource = null;
        externalLookup = null;
        barcodeLookupUnavailable = false;
        linkError = null;
        error = null;
      });
      final digits = barcodeText.text.trim();
      if (!RegExp(r'^(?:[0-9]{8}|[0-9]{12,14})$').hasMatch(digits)) {
        setState(() => barcodeError = '바코드 숫자 8자리 또는 12~14자리를 입력해 주세요.');
        return;
      }
      var checksum = 0;
      for (var i = 0; i < digits.length; i++) {
        final digit = digits.codeUnitAt(digits.length - 1 - i) - 48;
        checksum += digit * (i.isEven ? 1 : 3);
      }
      if (checksum == 0 || checksum % 10 != 0) {
        setState(() => barcodeError = '바코드 확인 숫자가 맞지 않아요. 다시 읽거나 입력해 주세요.');
        return;
      }
      final response = await Api.get(
        '/api/goods/barcodes/$digits',
        allowMissing: true,
      );
      if (!mounted) return;
      setState(() {
        if (response == null) {
          barcodeLookupUnavailable = true;
          return;
        }
        barcodeCode = response['barcode'] as String;
        barcodeConfirmationId = response['confirmation_search_id'] as String?;
        barcodeLookupSource = response['lookup_source'] as String?;
        externalLookup = response['external_lookup'] as String?;
        final item = response['item'];
        barcodeItem = item is Map ? Map<String, dynamic>.from(item) : null;
      });
    } catch (e) {
      if (!mounted) return;
      setState(() {
        barcodeError = readingPhoto
            ? '사진에서 바코드를 읽지 못했어요. 다시 찍거나 번호를 입력해 주세요.'
            : e.toString().replaceFirst('Exception: ', '');
      });
    } finally {
      if (mounted) setState(() => barcodeBusy = false);
    }
  }

  bool get showBarcodeLink =>
      barcodeLookupUnavailable || (barcodeCode != null && barcodeItem == null);

  String get barcodeSourceLabel => switch (barcodeLookupSource) {
    'demo' => '시연용 기본 상품 목록',
    'personal' => '내 스티커 연결 기록',
    'catalog' => '굿모닝 상품 DB',
    'seed' => '굿모닝 기본 상품 목록',
    'upcitemdb_live' => 'UPCitemdb 실시간 조회',
    'upcitemdb_cached' => 'UPCitemdb 이전 조회 기록',
    'upcitemdb' => 'UPCitemdb 검색 결과',
    _ => barcodeConfirmationId != null ? 'UPCitemdb 검색 결과' : '굿모닝 등록 상품',
  };

  String get barcodeLinkMessage {
    if (Api.demo) return '이 브라우저의 연결 기록과 시연 목록에서 찾지 못했어요. 상품 링크를 직접 연결할 수 있어요.';
    if (barcodeLookupUnavailable) {
      return '자동 조회를 사용할 수 없어요. 웹에서 바코드 번호로 검색하거나 상품 링크를 연결할 수 있어요.';
    }
    return switch (externalLookup) {
      'not_found' =>
        '등록된 상품과 UPCitemdb에서 이 번호를 찾지 못했어요. 웹에서 찾은 상품 링크를 연결할 수 있어요.',
      'rate_limited' => '외부 조회 한도에 도달했어요. 잠시 후 다시 시도하거나 바코드 번호로 웹에서 검색해 주세요.',
      'unavailable' => '외부 상품 DB에 연결하지 못했어요. 바코드 번호로 웹에서 검색하거나 상품 링크를 연결해 주세요.',
      'rejected' => '상품명을 입력해 사진으로 찾거나 올바른 상품 링크를 연결할 수 있어요.',
      _ => '아직 등록되지 않은 번호예요. 웹에서 상품을 찾은 뒤 아래에 이름과 링크를 연결해 주세요.',
    };
  }

  String? _albumProductPhoto(Map<String, dynamic>? item, String? code) {
    if (item == null || code == null) return null;
    if (item['product_image_asset'] case final String provided when Api.demo) {
      return provided;
    }
    return demoAlbum
        .where(
          (entry) =>
              entry['code']!.padLeft(14, '0') == code.padLeft(14, '0') &&
              (Api.demo || item['url'] == entry['url']),
        )
        .firstOrNull?['product_image_asset'];
  }

  Future<void> useBarcodeProduct(Map<String, dynamic> item, String code) async {
    StudySession.instance.action('barcode_select_product');
    final confirmationId = barcodeConfirmationId;
    final samplePhoto = _albumProductPhoto(item, code);
    if (confirmationId == null && samplePhoto == null) {
      close({'goods_barcode': code});
      return;
    }
    final photo = _productPhotoUri(item['product_image_url']);
    final title = item['title'] as String;
    final confirmed = await showDialog<bool>(
      context: context,
      builder: (dialogContext) => AlertDialog(
        title: const Text('이 상품이 맞나요?'),
        scrollable: true,
        content: Column(
          mainAxisSize: MainAxisSize.min,
          crossAxisAlignment: CrossAxisAlignment.start,
          children: [
            Text(title, style: const TextStyle(fontWeight: FontWeight.w700)),
            if (samplePhoto != null)
              Image.asset(
                samplePhoto,
                width: 260,
                height: 180,
                fit: BoxFit.contain,
              ),
            if (photo != null)
              Padding(
                padding: const EdgeInsets.only(top: 12),
                child: Image.network(
                  photo.toString(),
                  width: 260,
                  height: 180,
                  fit: BoxFit.contain,
                  semanticLabel: '$title 상품 사진',
                  webHtmlElementStrategy: WebHtmlElementStrategy.prefer,
                  errorBuilder: (_, _, _) =>
                      const Text('사진을 열지 못했어요. 상품 출처에서 확인해 주세요.'),
                ),
              )
            else
              const Text('상품 이름과 출처로 확인해 주세요.'),
            if (item['url'] is String)
              TextButton.icon(
                icon: const Icon(Icons.open_in_new, size: 16),
                label: const Text('상품 출처 보기'),
                onPressed: () => web.window.open(
                  item['url'],
                  '_blank',
                  'noopener,noreferrer',
                ),
              ),
          ],
        ),
        actions: [
          TextButton(
            onPressed: () => Navigator.of(dialogContext).pop(false),
            child: const Text('다른 상품이에요'),
          ),
          FilledButton(
            onPressed: () => Navigator.of(dialogContext).pop(true),
            child: Text(widget.relink ? '맞아요 · 상품 변경' : '맞아요 · 이 상품으로 만들기'),
          ),
        ],
      ),
    );
    if (!mounted || finished || barcodeConfirmationId != confirmationId) return;
    if (confirmed == true) {
      close({
        if (confirmationId != null) ...{
          'goods_search_id': confirmationId,
          'goods_candidate_id': item['id'] as String,
        } else
          'goods_barcode': code,
      });
    } else if (confirmed == false) {
      setState(() {
        barcodeItem = null;
        barcodeConfirmationId = null;
        barcodeLookupSource = null;
        externalLookup = 'rejected';
      });
    }
  }

  Future<void> readPackageText() async {
    StudySession.instance.action('goods_read_text');
    if (readingText || barcodeBusy || busy) return;
    setState(() {
      readingText = true;
      error = null;
    });
    try {
      final text = (await _readPackageText().toDart)?.toDart;
      if (!mounted || text == null) return;
      if (text.isEmpty) {
        setState(() => error = '읽을 수 있는 글자가 없어요. 포장이나 태그를 가까이 찍어 주세요.');
        return;
      }
      final words = text.replaceAll(RegExp(r'\s+'), ' ').trim();
      query.text = String.fromCharCodes(words.runes.take(80));
      setState(() => status = '읽은 글자를 확인하고 사진 검색에 쓸 시리즈명이나 품번을 남겨 주세요.');
    } catch (_) {
      if (mounted) {
        setState(() => error = '포장 글자를 읽지 못했어요. 사진 검색을 이용해 주세요.');
      }
    } finally {
      if (mounted) setState(() => readingText = false);
    }
  }

  void close(Map<String, String>? value) {
    if (finished) return;
    finished = true;
    generation++;
    FocusScope.of(context).unfocus();
    Navigator.of(context, rootNavigator: true).pop(value);
  }

  void useLink() {
    final link = Uri.tryParse(manualUrl.text.trim());
    const domains = [
      'naver.com',
      'coupang.com',
      'coupa.ng',
      'pokemonstore.co.kr',
      'daewonshop.com',
      'apppokemon.com',
      'amiami.com',
      'goodsmile.com',
      'suruga-ya.jp',
      'pokemoncenter-online.com',
      'gashapon.jp',
    ];
    if (link == null ||
        link.scheme != 'https' ||
        link.userInfo.isNotEmpty ||
        (link.hasPort && link.port != 443) ||
        !domains.any((d) => link.host == d || link.host.endsWith('.$d'))) {
      setState(
        () => linkError =
            '네이버·쿠팡·포켓몬스토어·AmiAmi·가샤폰 등 지원 사이트의 HTTPS 상품 링크를 입력해 주세요.',
      );
      return;
    }
    if (barcodeCode != null && manualTitle.text.trim().isEmpty) {
      setState(() => linkError = '다음에 이 바코드를 찾을 수 있도록 상품명을 입력해 주세요.');
      return;
    }
    close({
      'goods_manual_url': link.toString(),
      'goods_manual_title': manualTitle.text.trim(),
      'goods_barcode': ?barcodeCode,
    });
  }

  List<Widget> linkFields() => [
    TextField(
      controller: manualTitle,
      maxLength: 300,
      decoration: InputDecoration(
        labelText: barcodeCode == null ? '상품명 (선택)' : '상품명',
      ),
    ),
    TextField(
      controller: manualUrl,
      maxLength: 2048,
      onChanged: (_) {
        if (linkError != null) setState(() => linkError = null);
      },
      keyboardType: TextInputType.url,
      decoration: const InputDecoration(
        labelText: '판매처 상품 링크',
        hintText: 'https://…',
      ),
    ),
    if (linkError != null)
      Text(linkError!, style: const TextStyle(color: Color(0xffa3483b))),
    TextButton(
      onPressed: barcodeBusy ? null : useLink,
      child: Text(widget.relink ? '이 링크로 변경' : '이 링크로 연결하고 만들기'),
    ),
  ];

  Widget barcodeSearch() {
    final item = barcodeItem;
    final samplePhoto = _albumProductPhoto(item, barcodeCode);
    final photo = _productPhotoUri(item?['product_image_url']);
    final code = barcodeCode;
    final loading = barcodeBusy || readingText;
    return Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: [
        TextField(
          controller: barcodeText,
          enabled: !loading,
          keyboardType: TextInputType.number,
          onSubmitted: (_) => findBarcode(),
          onChanged: (_) => setState(() {
            if (barcodeCode != null || barcodeLookupUnavailable) {
              manualUrl.clear();
              manualTitle.clear();
            }
            barcodeCode = null;
            barcodeItem = null;
            barcodeConfirmationId = null;
            barcodeLookupSource = null;
            externalLookup = null;
            barcodeLookupUnavailable = false;
            barcodeError = null;
          }),
          decoration: InputDecoration(
            labelText: '바코드 번호',
            errorText: barcodeError,
            errorMaxLines: 3,
          ),
        ),
        Padding(
          padding: const EdgeInsets.only(top: 6),
          child: Row(
            children: [
              Expanded(
                child: FilledButton.icon(
                  style: _compact,
                  onPressed: loading ? null : () => findBarcode(scan: true),
                  icon: const Icon(Icons.qr_code_scanner),
                  label: const Text('바코드 스캔'),
                ),
              ),
              const SizedBox(width: 8),
              Expanded(
                child: OutlinedButton(
                  style: _compact,
                  onPressed: loading ? null : () => findBarcode(),
                  child: const Text('번호로 찾기'),
                ),
              ),
            ],
          ),
        ),
        if (barcodeBusy) const LinearProgressIndicator(),
        if (showBarcodeLink) ...[
          Text(barcodeLinkMessage),
          Align(
            alignment: Alignment.centerLeft,
            child: TextButton.icon(
              icon: const Icon(Icons.open_in_new),
              label: const Text('바코드 번호로 웹 검색'),
              onPressed: () => web.window.open(
                Uri.https('www.google.com', '/search', {
                  'q': '"${barcodeText.text.trim()}"',
                }).toString(),
                '_blank',
                'noopener,noreferrer',
              ),
            ),
          ),
          ...linkFields(),
        ],
        if (code != null && item != null)
          Card(
            child: ListTile(
              leading: samplePhoto != null
                  ? Image.asset(
                      samplePhoto,
                      width: 55,
                      height: 55,
                      fit: BoxFit.contain,
                    )
                  : photo == null
                  ? null
                  : Image.network(
                      photo.toString(),
                      width: 55,
                      height: 55,
                      fit: BoxFit.contain,
                      semanticLabel: '바코드 상품 사진',
                      webHtmlElementStrategy: WebHtmlElementStrategy.prefer,
                      errorBuilder: (_, _, _) =>
                          const Icon(Icons.broken_image_outlined),
                    ),
              title: Text(item['title'] as String),
              subtitle: Column(
                crossAxisAlignment: CrossAxisAlignment.start,
                children: [
                  Text(
                    barcodeSourceLabel,
                    style: const TextStyle(fontWeight: FontWeight.w700),
                  ),
                  if (barcodeConfirmationId != null)
                    const Text('실물과 같은 상품인지 확인해 주세요.'),
                  if (barcodeConfirmationId == null &&
                      barcodeLookupSource != 'personal')
                    Text(item['source'] as String),
                  ProductPhotoLink(item['product_image_url']),
                ],
              ),
              trailing: item['url'] == null
                  ? null
                  : IconButton(
                      tooltip: '상품 출처 보기',
                      icon: const Icon(Icons.open_in_new),
                      onPressed: () => web.window.open(
                        item['url'],
                        '_blank',
                        'noopener,noreferrer',
                      ),
                    ),
            ),
          ),
        if (code != null && item != null)
          FilledButton(
            onPressed: barcodeBusy ? null : () => useBarcodeProduct(item, code),
            child: Text(
              barcodeConfirmationId == null && samplePhoto == null
                  ? (widget.relink ? '이 바코드 상품으로 변경' : '이 바코드 상품으로 만들기')
                  : '이 상품 확인하기',
            ),
          ),
        const Divider(height: 24),
      ],
    );
  }

  Widget candidate(Map<String, dynamic> item) {
    final chosen = selected == item['id'];
    final observed = item['observed_at'] is num
        ? DateTime.fromMillisecondsSinceEpoch(
            (item['observed_at'] as num).toInt() * 1000,
          ).toLocal()
        : null;
    return Padding(
      padding: const EdgeInsets.only(bottom: 10),
      child: InkWell(
        onTap: () => setState(() => selected = item['id']),
        borderRadius: BorderRadius.circular(10),
        child: Container(
          padding: const EdgeInsets.all(10),
          decoration: BoxDecoration(
            color: chosen ? const Color(0xffdfeff3) : Colors.white,
            border: Border.all(
              color: chosen ? const Color(0xff426b79) : const Color(0xffcfdee4),
              width: chosen ? 2 : 1,
            ),
            borderRadius: BorderRadius.circular(10),
          ),
          child: Row(
            crossAxisAlignment: CrossAxisAlignment.start,
            children: [
              SizedBox(
                width: 64,
                height: 72,
                child: item['product_image_asset'] is String
                    ? Image.asset(
                        item['product_image_asset'],
                        fit: BoxFit.contain,
                      )
                    : item['image_data'] is String
                    ? Image.memory(
                        base64Decode(item['image_data']),
                        fit: BoxFit.contain,
                        errorBuilder: (_, e, s) =>
                            const Icon(Icons.image_outlined),
                      )
                    : const Icon(Icons.shopping_bag_outlined),
              ),
              const SizedBox(width: 10),
              Expanded(
                child: Column(
                  crossAxisAlignment: CrossAxisAlignment.start,
                  children: [
                    Text(
                      item['title'],
                      maxLines: 3,
                      overflow: TextOverflow.ellipsis,
                      style: const TextStyle(
                        fontSize: 13,
                        fontWeight: FontWeight.w600,
                      ),
                    ),
                    const SizedBox(height: 4),
                    Text(
                      '${item['source']}${item['price'] != null ? ' · ${item['price']}원' : ''}',
                      style: const TextStyle(fontSize: 11),
                    ),
                    Text(
                      Api.demo
                          ? '시연 목록에서 이름이 일치한 후보'
                          : item['basis'] == 'image'
                          ? '사진을 비교한 후보'
                          : '상품 설명을 비교한 후보',
                      style: const TextStyle(
                        fontSize: 10,
                        color: Color(0xff6b8088),
                      ),
                    ),
                    if (observed != null)
                      Text(
                        '${item['stale'] == true ? '이전 수집 정보 · ' : ''}${observed.year}.${observed.month}.${observed.day} 수집 · 최신 가격은 판매처에서 확인',
                        style: const TextStyle(
                          fontSize: 10,
                          color: Color(0xff6b8088),
                        ),
                      ),
                    if (item['url'] is String)
                      TextButton(
                        onPressed: () => web.window.open(
                          item['url'],
                          '_blank',
                          'noopener,noreferrer',
                        ),
                        child: const Text(
                          '상품 페이지 확인',
                          style: TextStyle(fontSize: 11),
                        ),
                      ),
                  ],
                ),
              ),
              Icon(
                chosen ? Icons.check_circle : Icons.radio_button_unchecked,
                color: const Color(0xff426b79),
                size: 21,
              ),
            ],
          ),
        ),
      ),
    );
  }

  @override
  Widget build(BuildContext context) {
    final phone = MediaQuery.sizeOf(context).width < 520;
    return AlertDialog(
      // Phones get narrow margins so two buttons fit side by side on one line.
      insetPadding: phone
          ? const EdgeInsets.symmetric(horizontal: 12, vertical: 24)
          : null,
      contentPadding: phone ? const EdgeInsets.fromLTRB(18, 16, 18, 0) : null,
      titlePadding: phone ? const EdgeInsets.fromLTRB(18, 20, 18, 0) : null,
      actionsPadding: phone ? const EdgeInsets.fromLTRB(18, 8, 18, 16) : null,
      title: Text(widget.relink ? '상품 링크 수정' : '어떤 굿즈인가요?'),
      content: SizedBox(
        width: 470,
        child: SingleChildScrollView(
          // Room for the first field's floating label, which sits above it.
          padding: const EdgeInsets.only(top: 8),
          child: Column(
            mainAxisSize: MainAxisSize.min,
            crossAxisAlignment: CrossAxisAlignment.start,
            children: [
              barcodeSearch(),
              TextField(
                controller: query,
                maxLength: 80,
                enabled: !busy && !readingText,
                decoration: const InputDecoration(
                  labelText: '상품명·캐릭터명 (선택)',
                  hintText: '예: 치이카와 하치와레 키링',
                ),
              ),
              Wrap(
                spacing: 8,
                children: [
                  OutlinedButton.icon(
                    onPressed: busy || readingText ? null : search,
                    icon: const Icon(Icons.search),
                    label: const Text(Api.demo ? '상품명으로 후보 찾기' : '사진으로 후보 찾기'),
                  ),
                  TextButton.icon(
                    onPressed: busy || readingText || barcodeBusy
                        ? null
                        : readPackageText,
                    icon: const Icon(Icons.text_fields),
                    label: Text(readingText ? '포장 글자 읽는 중…' : '포장 글자 읽기'),
                  ),
                ],
              ),
              const SizedBox(height: 12),
              if (busy) ...[
                const LinearProgressIndicator(),
                const SizedBox(height: 10),
              ],
              if (status.isNotEmpty)
                Text(status, style: const TextStyle(fontSize: 12, height: 1.6)),
              if (error != null)
                Padding(
                  padding: const EdgeInsets.symmetric(vertical: 8),
                  child: Text(
                    error!,
                    style: const TextStyle(
                      fontSize: 12,
                      color: Color(0xffa3483b),
                    ),
                  ),
                ),
              const SizedBox(height: 12),
              ...items.map(candidate),
              if (items.any((p) => p['affiliate'] == true))
                const Padding(
                  padding: EdgeInsets.only(bottom: 10),
                  child: Text(
                    '쿠팡 파트너스 링크를 통해 구매하면 운영자가 일정액의 수수료를 제공받을 수 있습니다. 가격·옵션·배송비는 판매처에서 확인해 주세요.',
                    style: TextStyle(fontSize: 10, height: 1.5),
                  ),
                ),
              ...sources
                  .where((s) => s['state'] != 'ok')
                  .map(
                    (s) => Padding(
                      padding: const EdgeInsets.only(bottom: 6),
                      child: Text(
                        '${s['source']}: ${s['message']}',
                        style: const TextStyle(
                          fontSize: 11,
                          height: 1.5,
                          color: Color(0xff637d88),
                        ),
                      ),
                    ),
                  ),
              Container(
                padding: const EdgeInsets.all(12),
                decoration: BoxDecoration(
                  color: const Color(0xffedf6f8),
                  borderRadius: BorderRadius.circular(8),
                ),
                child: const Text(
                  goodsGuidance,
                  style: TextStyle(fontSize: 12, height: 1.7),
                ),
              ),
              if (!widget.relink)
                TextButton.icon(
                  onPressed: busy ? null : () => close({'retry_photo': 'true'}),
                  icon: const Icon(Icons.add_a_photo_outlined),
                  label: const Text('사진 다시 선택'),
                ),
              if (!showBarcodeLink)
                ExpansionTile(
                  title: const Text('상품 링크 직접 연결'),
                  tilePadding: EdgeInsets.zero,
                  children: linkFields(),
                ),
            ],
          ),
        ),
      ),
      actions: _actions(context),
    );
  }

  static final _compact = ButtonStyle(
    padding: WidgetStateProperty.all(
      const EdgeInsets.symmetric(horizontal: 10),
    ),
  );

  /// On phones the main action takes a full-width line and the other two
  /// share the line below, instead of stacking down the right edge.
  List<Widget> _actions(BuildContext context) {
    final cancel = TextButton(
      onPressed: () => close(null),
      child: const Text('취소'),
    );
    final skip = widget.relink
        ? null
        : TextButton(
            onPressed: () => close({}),
            child: const Text('연결 없이 만들기'),
          );
    final create = FilledButton(
      onPressed: selected == null
          ? null
          : () => close({
              'goods_search_id': searchId!,
              'goods_candidate_id': selected!,
            }),
      child: Text(widget.relink ? '선택한 상품으로 변경' : '선택하고 만들기'),
    );
    if (MediaQuery.sizeOf(context).width >= 520) return [cancel, ?skip, create];
    return [
      SizedBox(
        width: double.infinity,
        child: Column(
          mainAxisSize: MainAxisSize.min,
          crossAxisAlignment: CrossAxisAlignment.stretch,
          children: [
            create,
            Row(
              children: [
                Expanded(child: cancel),
                if (skip != null) Expanded(child: skip),
              ],
            ),
          ],
        ),
      ),
    ];
  }
}
