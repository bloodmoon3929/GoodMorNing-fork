import 'dart:async';
import 'dart:convert';
import 'dart:typed_data';
import 'dart:ui' as ui;
import 'package:file_picker/file_picker.dart';
import 'package:material_ui/material_ui.dart';
import 'api.dart';
import 'collectors/collector_screens.dart';
import 'demo/demo_data_page.dart';
import 'photo_selection.dart';
import 'studio_dialog.dart';
import 'asset_actions.dart';
import 'goods_match_dialog.dart';
import 'account_dialog.dart';
import 'account_page.dart';
import 'nearby.dart';
import 'studio/cabinet_screen.dart';
import 'studio/notebook_model.dart';
import 'studio/notebook_repository.dart';
import 'studio/notebook_screen.dart';
import 'studio/notebook_view_model.dart';
import 'studio/sample_notebooks.dart';
import 'studio/studio_shell.dart';
import 'studio/sticker_preview.dart';
import 'studio/treasure.dart';
import 'package:web/web.dart' as web;

const ink = studioInk,
    blue = Color(0xff659bb7),
    sky = studioBackground,
    line = studioLine;
Future<void> main() async {
  WidgetsFlutterBinding.ensureInitialized();
  try {
    await Api.initialize();
  } catch (_) {
    runApp(
      MaterialApp(
        home: Scaffold(
          body: Center(
            child: Padding(
              padding: const EdgeInsets.all(24),
              child: Column(
                mainAxisSize: MainAxisSize.min,
                children: [
                  const Text(
                    '브라우저 저장 정보를 정리하지 못했어요. 다른 굿모닝 탭을 모두 닫고 다시 시도해 주세요.',
                  ),
                  TextButton(
                    onPressed: () => web.window.location.reload(),
                    child: const Text('다시 시도'),
                  ),
                ],
              ),
            ),
          ),
        ),
      ),
    );
    return;
  }
  runApp(const GoodMorning());
}

class GoodMorning extends StatelessWidget {
  const GoodMorning({super.key});
  @override
  Widget build(BuildContext context) => MaterialApp(
    title: '굿모닝 · 나의 작은 수집방',
    debugShowCheckedModeBanner: false,
    theme: ThemeData(
      useMaterial3: true,
      scaffoldBackgroundColor: sky,
      fontFamily: 'Pretendard',
      colorScheme: ColorScheme.fromSeed(
        seedColor: studioAccent,
        surface: Colors.white,
      ),
      textTheme: const TextTheme(
        bodyMedium: TextStyle(color: ink),
        titleLarge: TextStyle(color: ink, fontWeight: FontWeight.w700),
      ),
      filledButtonTheme: FilledButtonThemeData(
        style: FilledButton.styleFrom(
          backgroundColor: studioAccent,
          foregroundColor: Colors.white,
          padding: const EdgeInsets.symmetric(horizontal: 20, vertical: 12),
          shape: RoundedRectangleBorder(
            borderRadius: BorderRadius.circular(14),
          ),
        ),
      ),
      inputDecorationTheme: InputDecorationTheme(
        filled: true,
        fillColor: const Color(0xfffbfbfd),
        border: OutlineInputBorder(
          borderRadius: BorderRadius.circular(12),
          borderSide: const BorderSide(color: line),
        ),
        enabledBorder: OutlineInputBorder(
          borderRadius: BorderRadius.circular(12),
          borderSide: const BorderSide(color: line),
        ),
      ),
    ),
    home: Api.demo && Uri.base.queryParameters.containsKey('demo-admin')
        ? const DemoDataPage()
        : Api.demo && Uri.base.queryParameters.containsKey('demo-catalog')
        ? const DemoDataPage(catalog: true)
        : const Studio(),
  );
}

class Studio extends StatefulWidget {
  const Studio({super.key});
  @override
  State<Studio> createState() => _StudioState();
}

class _StudioState extends State<Studio> {
  List<Map<String, dynamic>> assets = [], jobs = [];
  List<Map<String, dynamic>> get stickerAssets =>
      assets.where((asset) => asset['kind'] == 'sticker').toList();
  List<Map<String, dynamic>> get polaroidAssets =>
      assets.where((asset) => asset['kind'] == 'photo').toList();
  Map<String, dynamic>? health;
  String? error;
  String _session = '';
  bool bookOpen = false;
  int tab = Uri.base.queryParameters.containsKey('browse')
      ? 3
      : Uri.base.queryParameters.containsKey('magnets')
      ? 2
      : 0;
  bool loading = true, polling = false;
  bool stickerDialogOpen = false, trashDialogOpen = false;
  bool accountDialogOpen = false, nearbyDialogOpen = false;
  int nearbyAlertSerial = 0;
  final nearby = NearbyController.instance;
  String accountLabel = '로그인';
  String search = '';
  bool libraryPolaroids = false;
  String libraryCategory = treasureCategories.first;
  TreasureSort librarySort = TreasureSort.newest;
  Timer? poll;
  final repository = NotebookRepository();
  late final notebook = NotebookViewModel(repository);
  final cabinet = NotebookViewModel(NotebookRepository());
  @override
  void initState() {
    super.initState();
    nearby.addListener(nearbyChanged);
    load();
    poll = Timer.periodic(const Duration(seconds: 2), (_) => pollJobs());
  }

  @override
  void dispose() {
    nearby.removeListener(nearbyChanged);
    nearby.stop();
    poll?.cancel();
    notebook.dispose();
    cabinet.dispose();
    super.dispose();
  }

  void nearbyChanged() {
    if (!mounted) return;
    setState(() {});
    if (nearby.alertSerial != nearbyAlertSerial) {
      nearbyAlertSerial = nearby.alertSerial;
      notify('근처에 굿모닝을 사용 중인 수집가가 있어요!');
    }
  }

  Future<void> showNearby() async {
    if (nearbyDialogOpen) return;
    nearbyDialogOpen = true;
    try {
      final login = await Navigator.push<bool>(
        context,
        MaterialPageRoute(
          builder: (_) => NearbyPage(
            diaryPage: repository.storageKey(notebook.document?.key ?? firstNotebookPage),
          ),
        ),
      );
      if (login == true && mounted) await showAccount();
    } finally {
      nearbyDialogOpen = false;
    }
  }

  void notify(String text) {
    if (mounted) {
      ScaffoldMessenger.of(context).showSnackBar(
        SnackBar(content: Text(text), behavior: SnackBarBehavior.floating),
      );
    }
  }

  Future<void> load() async {
    try {
      await Api.autoConnect();
    } catch (e) {
      if (mounted) {
        setState(() {
          loading = false;
          health = null;
          error = Api.errorMessage(e);
        });
      }
      return;
    }
    if (!Api.configured) {
      if (mounted) setState(() => loading = false);
      return;
    }
    try {
      final signupTicket = Api.signupTicket;
      if (signupTicket != null && mounted) {
        await Navigator.push(
          context,
          MaterialPageRoute(
            builder: (_) =>
                AccountPage(onboarding: true, signupTicket: signupTicket),
          ),
        );
      }
      var account = await Api.get('/auth/me');
      if (account['kind'] == 'member' && account['profile_ready'] != true) {
        if (!mounted) return;
        await Navigator.push(
          context,
          MaterialPageRoute(
            builder: (_) => const AccountPage(onboarding: true),
          ),
        );
        account = await Api.get('/auth/me');
      }
      final result = await Future.wait([
        Api.get('/api/assets'),
        Api.get('/api/jobs'),
        Api.get('/api/health'),
        Api.get('/auth/me'),
      ]);
      if (!mounted) return;
      if (_session != Api.token) {
        _session = Api.token;
        repository.bookId = '';
        notebook.reset();
        cabinet.reset();
        bookOpen = false;
      }
      setState(() {
        assets = List<Map<String, dynamic>>.from(result[0]);
        jobs = List<Map<String, dynamic>>.from(result[1]);
        health = Map<String, dynamic>.from(result[2]);
        accountLabel = Api.demo ? '시연 저장소' : result[3]['kind'] == 'member' ? '내 계정' : '로그인';
        loading = false;
        error = null;
      });
      if (!cabinet.editing) await cabinet.open(cabinetPage);
      await notebook.loadCover();
    } catch (e) {
      if (mounted) {
        setState(() {
          loading = false;
          health = null;
          error = Api.errorMessage(e);
        });
      }
    }
  }

  Future<void> pollJobs() async {
    if (polling ||
        !jobs.any((j) => ['queued', 'running'].contains(j['state']))) {
      return;
    }
    polling = true;
    try {
      final fresh = List<Map<String, dynamic>>.from(await Api.get('/api/jobs'));
      final completed = fresh.any(
        (j) =>
            j['state'] == 'completed' &&
            jobs.any(
              (old) => old['id'] == j['id'] && old['state'] != 'completed',
            ),
      );
      final library = completed
          ? List<Map<String, dynamic>>.from(await Api.get('/api/assets'))
          : assets;
      if (mounted) {
        setState(() {
          jobs = [
            ...jobs.where((j) => j['id'].toString().startsWith('upload-')),
            ...fresh,
          ];
          assets = library;
        });
      }
      if (completed) notify(Api.demo ? '사진 스티커를 보물함에 저장했어요!' : '새 볼록 스티커가 내 보물함에 도착했어요!');
    } catch (e) {
      if (mounted) {
        setState(() => error = Api.demo ? Api.errorMessage(e) : '서버 연결을 확인해 주세요. 만들던 작업은 서버에 남아 있어요.');
      }
    } finally {
      polling = false;
    }
  }

  Future<bool> openBook() async {
    if (health == null) {
      notify('저장한 다이어리를 보려면 서버에 다시 연결해 주세요.');
      return false;
    }
    final key = notebook.document?.key ?? firstNotebookPage;
    if (!await notebook.open(key, refreshPages: true) || !mounted) return false;
    setState(() => bookOpen = true);
    return true;
  }

  Future<void> chooseBook() async {
    if (notebook.busy || notebook.editing) return;
    try {
      final books = await repository.books();
      if (!mounted) return;
      final selection = await showStudioDialog<String>(
        context: context,
        builder: (dialog) => SimpleDialog(
          title: const Text('내 다이어리'),
          children: [
            for (final book in books)
              SimpleDialogOption(
                onPressed: () => Navigator.pop(dialog, book['id']),
                child: Text(book['title']),
              ),
            SimpleDialogOption(
              onPressed: () => Navigator.pop(dialog, 'new'),
              child: const Text('+ 다이어리 만들기'),
            ),
          ],
        ),
      );
      if (!mounted || selection == null) return;
      var book = selection;
      if (book == 'new') {
        var value = '';
        final title = await showStudioDialog<String>(
          context: context,
          builder: (dialog) => AlertDialog(
            title: const Text('새 다이어리'),
            content: TextField(
              maxLength: 24,
              autofocus: true,
              decoration: const InputDecoration(labelText: '다이어리 이름'),
              onChanged: (name) => value = name.trim(),
            ),
            actions: [
              TextButton(onPressed: () => Navigator.pop(dialog), child: const Text('취소')),
              FilledButton(
                onPressed: () {
                  if (value.isNotEmpty) Navigator.pop(dialog, value);
                },
                child: const Text('만들기'),
              ),
            ],
          ),
        );
        if (!mounted || title == null) return;
        book = await repository.createBook(title);
      }
      if (!mounted || notebook.busy || notebook.editing || book == repository.bookId) return;
      repository.bookId = book;
      notebook.reset();
      setState(() => bookOpen = false);
      await notebook.loadCover();
    } catch (error) {
      if (mounted) notify(Api.errorMessage(error));
    }
  }

  Future<void> addAsset(
    Map<String, dynamic> asset, {
    bool toCabinet = false,
  }) async {
    final model = toCabinet ? cabinet : notebook;
    if (model.busy) return;
    if (toCabinet) {
      if (model.document == null && !await model.open(cabinetPage)) {
        notify(Api.errorMessage(model.error ?? Exception('사물함을 불러오지 못했어요.')));
        return;
      }
      if (!model.editing) model.edit();
    } else if (!model.editing) {
      if (!await model.open(
            model.document?.key ?? firstNotebookPage,
            refreshPages: true,
          ) ||
          !mounted) {
        if (mounted && model.error != null) {
          notify(Api.errorMessage(model.error!));
        }
        return;
      }
      final key = await showStudioDialog<String>(
        context: context,
        builder: (dialog) => SimpleDialog(
          title: const Text('어느 장에 붙일까요?'),
          children: [
            for (final page in model.pages)
              SimpleDialogOption(
                onPressed: () => Navigator.pop(dialog, page),
                child: Text(NotebookDocument(page, null).pageLabel),
              ),
            SimpleDialogOption(
              onPressed: () => Navigator.pop(dialog, 'new'),
              child: const Text('새 장에 넣기'),
            ),
          ],
        ),
      );
      if (!mounted || key == null) return;
      if (key == 'new') {
        if (!await model.newPage()) return;
        model.edit();
      } else {
        if (key != model.document?.key && !await model.open(key)) {
          if (model.error != null) notify(Api.errorMessage(model.error!));
          return;
        }
        model.edit();
      }
    }
    if (!mounted) return;
    if (!model.add(NotebookRepository.sticker(asset))) {
      notify('이 화면에 스티커를 더 붙일 수 없어요.');
      return;
    }
    setState(() {
      if (!toCabinet) bookOpen = true;
      tab = toCabinet ? 0 : 2;
    });
  }

  Future<void> createSticker() async {
    if (stickerDialogOpen) return;
    stickerDialogOpen = true;
    Map<String, dynamic>? draft;
    try {
      while (mounted) {
        draft = await showStudioDialog<Map<String, dynamic>>(
          context: context,
          builder: (_) => const StickerDialog(),
        );
        if (draft == null || !mounted) return;
        final choice = await showStudioDialog<Map<String, String>>(
          context: context,
          builder: (_) => GoodsMatchDialog(draft: draft!),
        );
        if (choice == null || !mounted) return;
        if (choice['retry_photo'] == 'true') continue;
        (draft['fields'] as Map<String, String>).addAll(choice);
        break;
      }
    } finally {
      stickerDialogOpen = false;
    }
    if (draft == null || !mounted) return;
    final uploadId = 'upload-${DateTime.now().microsecondsSinceEpoch}';
    final stickerName = draft['name'] as String;
    setState(() {
      jobs.insert(0, {
        'id': uploadId,
        'name': stickerName,
        'state': 'uploading',
        'progress': 0,
        'message': Api.demo ? '사진을 저장하고 있어요…' : '사진을 보내고 있어요…',
      });
      tab = 1;
    });
    try {
      final result = Map<String, dynamic>.from(
        await Api.upload(
          '/api/stickers',
          draft['photo'] as Uint8List,
          draft['filename'] as String,
          Map<String, String>.from(draft['fields'] as Map),
        ),
      );
      if (!mounted) return;
      setState(() {
        jobs.removeWhere((j) => j['id'] == uploadId);
        jobs.insert(0, {
          ...result,
          'name': stickerName,
          'progress': 0,
          'message': Api.demo ? '사진을 저장하고 있어요…' : '누끼를 준비하고 있어요',
        });
      });
      pollJobs();
    } catch (e) {
      if (!mounted) return;
      setState(() {
        jobs.removeWhere((j) => j['id'] == uploadId);
        jobs.insert(0, {
          'id': uploadId,
          'name': stickerName,
          'state': 'failed',
          'message': '${Api.demo ? '사진 저장 실패' : '사진 전송 실패'} · ${Api.errorMessage(e)}',
        });
      });
      notify(Api.demo ? '사진을 저장하지 못했어요. 보물함에서 오류를 확인해 주세요.' : '사진을 보내지 못했어요. 에셋 화면에서 오류를 확인해 주세요.');
    }
  }

  Widget thumbnail(
    Map<String, dynamic> asset, {
    double? width,
    double? height,
  }) => SizedBox(
    width: width,
    height: height,
    child: FutureBuilder<Uint8List>(
      future: Api.image(asset['thumbnail']),
      builder: (_, snapshot) => snapshot.hasData
          ? Image.memory(
              snapshot.data!,
              width: width,
              height: height,
              fit: BoxFit.contain,
              errorBuilder: (_, e, s) =>
                  const Icon(Icons.broken_image_outlined, color: blue),
            )
          : snapshot.hasError
          ? const Icon(Icons.broken_image_outlined, color: blue)
          : const Center(child: CircularProgressIndicator(strokeWidth: 2)),
    ),
  );
  Future<void> reconnect() async {
    if (loading) return;
    nearby.stop();
    Api.resetConnection();
    setState(() {
      loading = true;
      health = null;
      error = null;
    });
    await load();
  }

  void navigate(int value) => setState(() => tab = value);

  Future<void> showFriends() async {
    try {
      final account = await Api.get('/auth/me');
      if (!mounted) return;
      if (account['kind'] == 'member') {
        await openCollectorsInbox(context);
      } else {
        await showAccount();
      }
    } catch (failure) {
      if (mounted) notify(Api.errorMessage(failure));
    }
  }

  Future<void> showAccount() async {
    if (Api.demo) {
      await Navigator.push(context, MaterialPageRoute(builder: (_) => const DemoDataPage(community: true)));
      return;
    }
    if (accountDialogOpen) return;
    accountDialogOpen = true;
    try {
      final account = await Api.get('/auth/me');
      if (!mounted) return;
      if (account['kind'] == 'member') {
        await Navigator.push(
          context,
          MaterialPageRoute(builder: (_) => const AccountPage()),
        );
        if (!mounted) return;
        if (_session != Api.token) {
          notebook.reset();
          cabinet.reset();
          setState(() {
            assets = [];
            jobs = [];
            health = null;
            bookOpen = false;
            loading = true;
          });
        }
        await load();
      } else {
        await Navigator.push(context, MaterialPageRoute<void>(
          builder: (_) => const LoginPage(),
        ));
      }
    } catch (e) {
      notify(e.toString().replaceFirst('Exception: ', ''));
    } finally {
      accountDialogOpen = false;
    }
  }

  @override
  Widget build(BuildContext context) => StudioShell(
    tab: tab,
    onNavigate: navigate,
    onFriends: showFriends,
    onNearby: showNearby,
    onAccount: showAccount,
    accountLabel: accountLabel,
    onReconnect: reconnect,
    connected: health != null,
    loading: loading,
    nearbyActive: nearby.active,
    body: (wide) => switch (tab) {
      0 => ListenableBuilder(
        listenable: notebook,
        builder: (_, _) => CabinetScreen(
        model: cabinet,
        diaryTitle: notebook.coverTitle,
        wide: wide,
        connected: health != null,
        assets: stickerAssets,
        onNotebook: () => navigate(2),
        onAssets: () => navigate(1),
        ),
      ),
      1 =>
        loading
            ? const Center(child: CircularProgressIndicator())
            : health == null && assets.isEmpty
            ? Center(
                child: Padding(
                  padding: const EdgeInsets.all(24),
                  child: Column(
                    mainAxisSize: MainAxisSize.min,
                    children: [
                      Text(error ?? '내 보물함을 열려면 서버에 연결해 주세요.'),
                      const SizedBox(height: 12),
                      FilledButton(
                        onPressed: reconnect,
                        child: const Text('다시 시도'),
                      ),
                    ],
                  ),
                ),
              )
            : library(wide),
      2 => NotebookScreen(
        model: notebook,
        repository: repository,
        assets: stickerAssets,
        polaroids: polaroidAssets,
        onPolaroidCreated: (asset) =>
            setState(() => assets = [asset, ...assets]),
        wide: wide,
        open: bookOpen,
        onOpen: openBook,
        onBooks: chooseBook,
        onClose: () => setState(() => bookOpen = false),
        onAssets: () => navigate(1),
      ),
      _ => SampleNotebooks(wide: wide),
    },
  );

  Widget assetCard(Map<String, dynamic> asset, {bool compact = false}) =>
      InkWell(
        onTap: () => showAsset(asset),
        borderRadius: BorderRadius.circular(8),
        child: Container(
          padding: const EdgeInsets.all(12),
          decoration: BoxDecoration(
            color: Colors.white,
            border: Border.all(color: const Color(0xffc9dfe9)),
            borderRadius: BorderRadius.circular(8),
          ),
          child: Column(
            children: [
              Expanded(child: thumbnail(asset)),
              const SizedBox(height: 8),
              Text(
                asset['name'],
                maxLines: 1,
                overflow: TextOverflow.ellipsis,
                style: const TextStyle(
                  fontSize: 12,
                  fontWeight: FontWeight.w600,
                ),
              ),
              if (!compact)
                Text(
                  asset['kind'] == 'photo'
                      ? '폴라로이드'
                      : asset['engine'] == 'sam3d-sample'
                      ? '기본 스티커'
                      : '내가 만든 스티커',
                  style: const TextStyle(fontSize: 9, color: blue),
                ),
            ],
          ),
        ),
      );
  Future<void> _relink(Map<String, dynamic> asset) async {
    try {
      final bytes = await Api.image(asset['thumbnail']);
      if (!mounted) return;
      final choice = await showStudioDialog<Map<String, String>>(
        context: context,
        builder: (_) => GoodsMatchDialog(
          relink: true,
          draft: {
            'photo': bytes,
            'filename': 'sticker.png',
            'name': asset['name'],
            'fields': <String, String>{},
          },
        ),
      );
      if (!mounted ||
          choice == null ||
          choice.isEmpty ||
          choice.containsKey('retry_photo')) {
        return;
      }
      final response = await Api.put(
        '/api/goods/assets/${Uri.encodeComponent(asset['id'])}/product',
        choice,
      );
      if (!mounted) return;
      setState(() {
        assets = [
          for (final previous in assets)
            if (previous['id'] == asset['id'])
              {...previous, 'metadata': response['metadata']}
            else
              previous,
        ];
      });
      notify('연결한 상품을 변경했어요.');
    } catch (failure) {
      notify(Api.errorMessage(failure));
    }
  }

  Future<void> showAsset(Map<String, dynamic> asset) async {
    final action = await showStudioDialog<String>(
      context: context,
      builder: (ctx) => AlertDialog(
        title: Text(asset['name']),
        content: SizedBox(
          width: 300,
          height: 340,
          child: Column(
            children: [
              Expanded(
                child: asset['kind'] == 'sticker'
                    ? StickerPreview(child: thumbnail(asset))
                    : thumbnail(asset),
              ),
              if (asset['metadata']?['goods'] is Map) ...[
                const SizedBox(height: 10),
                Text(
                  asset['metadata']['goods']['title'],
                  maxLines: 2,
                  overflow: TextOverflow.ellipsis,
                  style: const TextStyle(fontSize: 12),
                ),
                if (asset['metadata']['goods']['url'] is String)
                  TextButton.icon(
                  onPressed: () => web.window.open(
                    asset['metadata']['goods']['url'],
                    '_blank',
                    'noopener,noreferrer',
                  ),
                  icon: const Icon(Icons.open_in_new, size: 16),
                  label: const Text('연결한 굿즈 보기'),
                ),
                if (asset['metadata']['goods']['product_image_asset'] case final String path when Api.demo)
                  Image.asset(path, width: 88, height: 88, fit: BoxFit.contain),
                ProductPhotoLink(
                  asset['metadata']['goods']['product_image_url'],
                ),
                if (asset['metadata']['goods']['affiliate'] == true)
                  const Text(
                    '쿠팡 파트너스 링크를 통해 구매하면 운영자가 일정액의 수수료를 제공받을 수 있습니다.',
                    style: TextStyle(fontSize: 10, height: 1.4),
                  ),
              ],
            ],
          ),
        ),
        actions: [
          if (asset['kind'] == 'sticker' && asset['engine'] != 'sam3d-sample')
            OutlinedButton(
              onPressed: () => Navigator.pop(ctx, 'relink'),
              child: const Text('상품 링크 수정'),
            ),
          if (asset['engine'] != 'sam3d-sample')
            TextButton.icon(
              onPressed: () => Navigator.pop(ctx, 'delete'),
              icon: const Icon(Icons.delete_outline, color: Color(0xffa9453c)),
              label: const Text(
                '삭제',
                style: TextStyle(color: Color(0xffa9453c)),
              ),
            ),
          TextButton(
            onPressed: () => Navigator.pop(ctx),
            child: const Tooltip(
              message: '닫기',
              child: Icon(Icons.close, semanticLabel: '닫기'),
            ),
          ),
          if (asset['kind'] == 'sticker')
            OutlinedButton.icon(
              onPressed: () {
                Navigator.pop(ctx);
                addAsset(asset, toCabinet: true);
              },
              icon: const Icon(Icons.inventory_2_outlined, size: 17),
              label: const Text('사물함에 붙이기'),
            ),
          FilledButton.icon(
            onPressed: () {
              Navigator.pop(ctx);
              addAsset(asset);
            },
            icon: const Icon(Icons.add, size: 17),
            label: const Text('다이어리에 붙이기'),
          ),
        ],
      ),
    );
    if (action == 'relink' && mounted) {
      await _relink(asset);
      return;
    }
    if (action == 'delete' &&
        mounted &&
        await confirmAssetDeletion(context, asset)) {
      if (!mounted) return;
      setState(() => assets.removeWhere((a) => a['id'] == asset['id']));
      notify('휴지통으로 옮겼어요. 잘못 삭제했다면 복구할 수 있어요.');
    }
  }

  Future<void> openTrash() async {
    if (trashDialogOpen) return;
    trashDialogOpen = true;
    try {
      await showStudioDialog(
        context: context,
        builder: (_) => const AssetTrashDialog(),
      );
      final fresh = List<Map<String, dynamic>>.from(
        await Api.get('/api/assets'),
      );
      if (mounted) setState(() => assets = fresh);
    } catch (e) {
      notify(e.toString());
    } finally {
      trashDialogOpen = false;
    }
  }

  Future<void> addPolaroid() async {
    try {
      final picked = await FilePicker.platform.pickFiles(
        type: FileType.image,
        withData: true,
      );
      final file = picked?.files.single;
      final bytes = file?.bytes;
      if (file == null || bytes == null) return;
      final asset = await repository.uploadPolaroid(bytes, file.name);
      if (mounted) {
        setState(() {
          assets = [asset, ...assets];
          libraryPolaroids = true;
        });
        notify('폴라로이드를 내 보물함에 넣었어요.');
      }
    } catch (error) {
      notify(Api.errorMessage(error));
    }
  }

  Widget library(bool wide) {
    final kind = libraryPolaroids ? polaroidAssets : stickerAssets;
    final searched = kind
        .where((a) => a['name'].toString().contains(search))
        .toList();
    final counts = <String, int>{};
    for (final asset in searched) {
      final category = treasureCategory(asset);
      counts[category] = (counts[category] ?? 0) + 1;
    }
    final category = libraryPolaroids || !counts.containsKey(libraryCategory)
        ? treasureCategories.first
        : libraryCategory;
    final filtered = sortTreasures(
      searched.where(
        (a) =>
            category == treasureCategories.first ||
            treasureCategory(a) == category,
      ),
      librarySort,
    );
    return ListView(
      padding: EdgeInsets.fromLTRB(wide ? 24 : 12, 16, wide ? 24 : 12, 24),
      children: [
        Padding(
          padding: const EdgeInsets.only(bottom: 16),
          child: Row(
            children: [
              const Text(
                '내 보물함',
                style: TextStyle(fontSize: 20, fontWeight: FontWeight.bold),
              ),
              const Spacer(),
              TextButton.icon(
                onPressed: openTrash,
                icon: const Icon(Icons.delete_outline, size: 18),
                label: const Text('휴지통'),
              ),
            ],
          ),
        ),
        Row(
          children: [
            Expanded(
              child: TextField(
                onChanged: (s) => setState(() => search = s),
                decoration: const InputDecoration(
                  hintText: '내 에셋 찾기',
                  prefixIcon: Icon(Icons.search, size: 20),
                ),
              ),
            ),
            const SizedBox(width: 12),
            FilledButton.icon(
              onPressed: libraryPolaroids ? addPolaroid : createSticker,
              icon: Icon(
                libraryPolaroids ? Icons.add_a_photo_outlined : Icons.add,
                size: 18,
              ),
              label: Text(libraryPolaroids ? '폴라로이드 추가' : '스티커 만들기'),
            ),
          ],
        ),
        const SizedBox(height: 14),
        Wrap(
          spacing: 10,
          runSpacing: 8,
          crossAxisAlignment: WrapCrossAlignment.center,
          children: [
            SegmentedButton<bool>(
              showSelectedIcon: false,
              segments: [
                ButtonSegment(
                  value: false,
                  icon: const Icon(Icons.auto_awesome_outlined, size: 18),
                  label: Text('스티커 ${stickerAssets.length}'),
                ),
                ButtonSegment(
                  value: true,
                  icon: const Icon(Icons.photo_outlined, size: 18),
                  label: Text('폴라로이드 ${polaroidAssets.length}'),
                ),
              ],
              selected: {libraryPolaroids},
              onSelectionChanged: (value) =>
                  setState(() => libraryPolaroids = value.first),
            ),
            DropdownButton<TreasureSort>(
              value: librarySort,
              underline: const SizedBox.shrink(),
              items: [
                for (final sort in TreasureSort.values)
                  DropdownMenuItem(value: sort, child: Text(sort.label)),
              ],
              onChanged: (value) {
                if (value != null) setState(() => librarySort = value);
              },
            ),
          ],
        ),
        if (!libraryPolaroids && counts.isNotEmpty) ...[
          const SizedBox(height: 10),
          Wrap(
            spacing: 6,
            runSpacing: 6,
            children: [
              for (final option in treasureCategories)
                if (option == treasureCategories.first ||
                    counts.containsKey(option))
                  ChoiceChip(
                    label: Text(
                      option == treasureCategories.first
                          ? '$option ${searched.length}'
                          : '$option ${counts[option]}',
                    ),
                    selected: category == option,
                    onSelected: (_) => setState(() => libraryCategory = option),
                  ),
            ],
          ),
        ],
        if (jobs.isNotEmpty) ...[
          const SizedBox(height: 20),
          ...jobs
              .where((j) => j['state'] != 'completed')
              .take(4)
              .map(
                (j) => Container(
                  margin: const EdgeInsets.only(bottom: 10),
                  padding: const EdgeInsets.all(16),
                  decoration: BoxDecoration(
                    color: Colors.white,
                    border: Border.all(color: line),
                    borderRadius: BorderRadius.circular(14),
                  ),
                  child: Column(
                    crossAxisAlignment: CrossAxisAlignment.start,
                    children: [
                      Text(
                        j['name'] ?? '새 스티커',
                        style: const TextStyle(fontWeight: FontWeight.bold),
                      ),
                      const SizedBox(height: 8),
                      Text(
                        j['message'] ?? '',
                        style: TextStyle(
                          fontSize: 12,
                          color: j['state'] == 'failed' ? Colors.red : blue,
                        ),
                      ),
                      if (j['state'] != 'failed') ...[
                        const SizedBox(height: 10),
                        LinearProgressIndicator(
                          value: j['state'] == 'uploading'
                              ? null
                              : ((j['progress'] ?? 0) as num) / 100,
                          backgroundColor: sky,
                          color: blue,
                        ),
                      ],
                    ],
                  ),
                ),
              ),
        ],
        const SizedBox(height: 22),
        Text(
          '${filtered.length}개의 소중한 취향',
          style: const TextStyle(fontSize: 12, color: blue),
        ),
        const SizedBox(height: 12),
        if (filtered.isEmpty)
          Padding(
            padding: const EdgeInsets.all(40),
            child: Center(
              child: Text(
                libraryPolaroids
                    ? '아직 폴라로이드가 없어요. 사진을 올려 다이어리에 붙여 보세요.'
                    : '아직 모은 에셋이 없어요. 사진으로 스티커를 만들어 보세요.',
              ),
            ),
          ),
        GridView.builder(
          shrinkWrap: true,
          physics: const NeverScrollableScrollPhysics(),
          gridDelegate: SliverGridDelegateWithMaxCrossAxisExtent(
            maxCrossAxisExtent: wide ? 204 : 150,
            childAspectRatio: .86,
            crossAxisSpacing: 8,
            mainAxisSpacing: 8,
          ),
          itemCount: filtered.length,
          itemBuilder: (_, i) => assetCard(filtered[i]),
        ),
      ],
    );
  }
}

class StickerDialog extends StatefulWidget {
  const StickerDialog({super.key});
  @override
  State<StickerDialog> createState() => _StickerDialogState();
}

class _StickerDialogState extends State<StickerDialog> {
  final name = TextEditingController();
  Uint8List? bytes;
  String filename = '', error = '';
  bool wholeImage = false, marked = false, finished = false;
  double ratio = 1;
  Rect box = const Rect.fromLTRB(.05, .05, .95, .95);
  @override
  void dispose() {
    name.dispose();
    super.dispose();
  }

  Future<void> pick() async {
    FocusScope.of(context).unfocus();
    try {
      final result = await FilePicker.platform.pickFiles(
        type: FileType.image,
        withData: true,
      );
      if (result == null || !mounted) return;
      final f = result.files.single;
      if (f.size > 16 * 1024 * 1024) {
        setState(() => error = '사진은 16MB 이하로 선택해 주세요.');
        return;
      }
      final codec = await ui.instantiateImageCodec(f.bytes!);
      final frame = await codec.getNextFrame();
      final value = frame.image.width / frame.image.height;
      frame.image.dispose();
      codec.dispose();
      if (mounted) {
        setState(() {
          bytes = f.bytes;
          filename = f.name;
          ratio = value;
          marked = false;
          box = const Rect.fromLTRB(.05, .05, .95, .95);
          error = '';
          if (name.text.isEmpty) name.text = f.name.split('.').first;
        });
      }
    } catch (e) {
      if (mounted) {
        setState(() => error = '사진을 열 수 없어요. PNG, JPEG, WebP를 선택해 주세요.');
      }
    }
  }

  void close([Map<String, dynamic>? result]) {
    if (finished || !mounted) return;
    finished = true;
    FocusScope.of(context).unfocus();
    Navigator.of(context, rootNavigator: true).pop(result);
  }

  void submit() {
    if (finished) return;
    if (bytes == null || name.text.trim().isEmpty) {
      setState(() => error = '사진과 스티커 이름을 입력해 주세요.');
      return;
    }
    if (!wholeImage && (!marked || box.width < .02 || box.height < .02)) {
      setState(() => error = '사진에서 굿즈를 감싸는 사각형을 먼저 그려 주세요.');
      return;
    }
    close({
      'name': name.text.trim(),
      'photo': bytes!,
      'filename': filename,
      'fields': <String, String>{
        'name': name.text.trim(),
        'engine': 'sam2-gaussian',
        'background': 'auto',
        'box': jsonEncode(wholeImage ? [0, 0, 1, 1] : [box.left, box.top, box.right, box.bottom]),
      },
    });
  }

  @override
  Widget build(BuildContext context) => AlertDialog(
    title: Column(
      mainAxisSize: MainAxisSize.min,
      crossAxisAlignment: CrossAxisAlignment.start,
      children: [
        const Text(Api.demo ? '사진 스티커 만들기' : '볼록 스티커 만들기'),
        if (error.isNotEmpty)
          Padding(
            padding: const EdgeInsets.only(top: 8),
            child: Text(
              error,
              style: const TextStyle(color: Colors.red, fontSize: 12),
            ),
          ),
      ],
    ),
    content: SizedBox(
      width: 470,
      child: SingleChildScrollView(
        child: Column(
          mainAxisSize: MainAxisSize.min,
          crossAxisAlignment: CrossAxisAlignment.start,
          children: [
            const Text(
              '좋아하는 굿즈가 잘 보이는 사진 한 장을 골라 주세요.',
              style: TextStyle(fontSize: 12, color: blue),
            ),
            const SizedBox(height: 18),
            TextField(
              controller: name,
              maxLength: 60,
              enabled: !finished,
              decoration: const InputDecoration(
                labelText: '스티커 이름',
                hintText: '예: 나의 토끼 키링',
              ),
            ),
            const SizedBox(height: 6),
            SizedBox(
              width: double.infinity,
              child: OutlinedButton.icon(
                onPressed: finished ? null : pick,
                icon: const Icon(Icons.add_photo_alternate_outlined),
                label: Text(bytes == null ? '사진 선택' : '다른 사진 선택'),
              ),
            ),
            if (bytes != null) ...[
              const SizedBox(height: 12),
              const Text(
                '사진 위는 영역 선택, 사진 밖은 스크롤입니다.',
                style: TextStyle(fontSize: 11, color: blue),
              ),
              const SizedBox(height: 8),
              PhotoSelection(
                key: ValueKey(bytes),
                bytes: bytes!,
                ratio: ratio,
                selection: marked && !wholeImage ? box : null,
                enabled: !wholeImage,
                onChanged: (value) => setState(() {
                  box = value;
                  marked = value.width >= .02 && value.height >= .02;
                  error = marked ? '' : '선택 영역을 조금 더 크게 그려 주세요.';
                }),
              ),
              CheckboxListTile(
                value: wholeImage,
                onChanged: (v) => setState(() {
                  wholeImage = v!;
                  error = '';
                }),
                title: const Text(
                  Api.demo ? '사진 전체 사용' : '사진 전체에서 가운데 굿즈 찾기',
                  style: TextStyle(fontSize: 11),
                ),
                contentPadding: EdgeInsets.zero,
                controlAffinity: ListTileControlAffinity.leading,
              ),
            ],
            const SizedBox(height: 12),
            const Text(
              Api.demo
                  ? '고른 영역을 사진 스티커로 저장해요. 결과는 이 브라우저에 남아요.'
                  : 'SAM 2 누끼 → YOLO 깊이 추정 → 볼록 스티커\n사진과 결과는 내 PC에 저장돼요.',
              style: TextStyle(fontSize: 11, color: blue, height: 1.8),
            ),
          ],
        ),
      ),
    ),
    actions: [
      TextButton(onPressed: () => close(), child: const Text('취소')),
      FilledButton(
        onPressed: bytes == null ? null : submit,
        child: const Text('다음 · 굿즈 연결'),
      ),
    ],
  );
}
