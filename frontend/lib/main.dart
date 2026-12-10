import 'dart:async';
import 'dart:typed_data';

import 'package:file_picker/file_picker.dart';
import 'package:material_ui/material_ui.dart';

import 'api.dart';
import 'collectors/collector_records.dart';
import 'collectors/collector_repository.dart';
import 'collectors/collector_screens.dart';
import 'collectors/friend_alerts.dart';
import 'collectors/diary_sharing.dart';
import 'demo/demo_data_page.dart';
import 'studio/sticker_dialog.dart';
import 'studio_dialog.dart';
import 'asset_actions.dart';
import 'goods_match_dialog.dart';
import 'account_dialog.dart';
import 'account_page.dart';
import 'nearby.dart';
import 'studio/book_board.dart';
import 'studio/cabinet_screen.dart';
import 'studio/notebook_model.dart';
import 'studio/notebook_repository.dart';
import 'studio/notebook_screen.dart';
import 'studio/notebook_view_model.dart';
import 'studio/intro_cards.dart';
import 'studio/page_guide.dart';
import 'studio/sample_notebooks.dart';
import 'studio/studio_shell.dart';
import 'studio/study_session.dart';
import 'studio/sticker_preview.dart';
import 'studio/treasure.dart';

import 'package:web/web.dart' as web;

const ink = studioInk,
    blue = Color(0xff659bb7),
    sky = studioBackground,
    line = studioLine;
Future<void> main() async {
  WidgetsFlutterBinding.ensureInitialized();
  _recordErrorsInStudy();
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

/// Uncaught errors are counted in the study log by kind only.
void _recordErrorsInStudy() {
  final flutterErrors = FlutterError.onError;
  FlutterError.onError = (details) {
    StudySession.instance.error(details.exception, library: details.library);
    flutterErrors?.call(details);
  };
  final dispatcher = WidgetsBinding.instance.platformDispatcher;
  final platformErrors = dispatcher.onError;
  dispatcher.onError = (error, stack) {
    StudySession.instance.error(error);
    return platformErrors?.call(error, stack) ?? false;
  };
}

class GoodMorning extends StatelessWidget {
  const GoodMorning({super.key});
  @override
  Widget build(BuildContext context) => MaterialApp(
    navigatorObservers: [StudySession.instance.navigation],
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

  /// Diaries in the safe, as `{id, title}`.
  List<Map<String, dynamic>> books = [];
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
  late final notebook = NotebookViewModel(
    repository,
    onAction: StudySession.instance.action,
  );
  final cabinet = NotebookViewModel(
    NotebookRepository(),
    onAction: StudySession.instance.action,
  );
  @override
  void initState() {
    super.initState();
    nearby.addListener(nearbyChanged);
    friendAlerts.addListener(friendsChanged);
    friendAlerts.start();
    // First visit: swipe through the intro pictures, if there are any.
    WidgetsBinding.instance.addPostFrameCallback((_) {
      if (mounted) IntroCards.maybeShow(context);
    });
    load();
    poll = Timer.periodic(const Duration(seconds: 2), (_) => pollJobs());
  }

  @override
  void dispose() {
    nearby.removeListener(nearbyChanged);
    friendAlerts.removeListener(friendsChanged);
    friendAlerts.stop();
    nearby.stop();
    poll?.cancel();
    notebook.dispose();
    cabinet.dispose();
    super.dispose();
  }

  final friendAlerts = FriendAlerts.instance;
  int friendArrivalSerial = 0;

  void friendsChanged() {
    if (!mounted) return;
    setState(() {});
    if (friendAlerts.arrivalSerial != friendArrivalSerial) {
      friendArrivalSerial = friendAlerts.arrivalSerial;
      if (friendAlerts.arrival case final text?) notify(text);
    }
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
          settings: const RouteSettings(name: 'radar'),
          builder: (_) => const NearbyPage(),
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
            settings: const RouteSettings(name: 'onboarding'),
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
            settings: const RouteSettings(name: 'onboarding'),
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
        accountLabel = Api.demo
            ? '시연 저장소'
            : result[3]['kind'] == 'member'
            ? '내 계정'
            : '로그인';
        loading = false;
        error = null;
      });
      // Load the safe, the diary list and the first diary together in the
      // background, so the diary tab opens without waiting on the network.
      await Future.wait([
        if (!cabinet.editing) cabinet.open(cabinetPage),
        notebook.loadCover(),
        loadBooks(),
        notebook.prefetch().then(NotebookImage.warm),
      ]);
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
      for (final job in fresh) {
        final finished = ['completed', 'failed'].contains(job['state']);
        final wasRunning = jobs.any(
          (old) =>
              old['id'] == job['id'] &&
              ['queued', 'running'].contains(old['state']),
        );
        if (finished && wasRunning) {
          StudySession.instance.result(
            'sticker_job',
            job['state'] == 'completed',
            reason: job['state'] == 'failed' ? 'job_failed' : null,
          );
        }
      }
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
      if (completed) {
        notify(Api.demo ? '사진 스티커를 보물함에 저장했어요!' : '새 볼록 스티커가 내 보물함에 도착했어요!');
      }
    } catch (e) {
      if (mounted) {
        setState(
          () => error = Api.demo
              ? Api.errorMessage(e)
              : '서버 연결을 확인해 주세요. 만들던 작업은 서버에 남아 있어요.',
        );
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

  /// Reads the diary list. A server that predates multiple diaries only
  /// has the first one, so fall back to it instead of failing.
  Future<List<Map<String, dynamic>>> loadBooks() async {
    List<Map<String, dynamic>> list;
    try {
      list = await repository.books();
    } catch (_) {
      list = [
        {
          'id': '',
          'title': repository.bookId.isEmpty
              ? notebook.coverTitle
              : NotebookViewModel.defaultCoverTitle,
        },
      ];
    }
    if (mounted) setState(() => books = list);
    return list;
  }

  /// Takes a diary out of the safe and shows its cover.
  Future<void> openDiary(String book) async {
    if (notebook.busy || notebook.editing) {
      setState(() => tab = 2);
      return;
    }
    if (book != repository.bookId) {
      repository.bookId = book;
      notebook.reset();
      setState(() {
        bookOpen = false;
        tab = 2;
      });
      await notebook.loadCover();
      return;
    }
    if (mounted) {
      setState(() {
        if (tab == 0) bookOpen = false;
        tab = 2;
      });
    }
  }

  Future<void> newDiary() async {
    StudySession.instance.action('diary_create');
    var value = '';
    var visibility = 'private';
    final canShare = !Api.demo && Api.token.startsWith('member.');
    final title = await showStudioDialog<String>(
      context: context,
      screen: 'diary_create',
      builder: (dialog) => AlertDialog(
        title: const Text('새 다이어리'),
        content: StatefulBuilder(
          builder: (context, update) => Column(
            mainAxisSize: MainAxisSize.min,
            crossAxisAlignment: CrossAxisAlignment.start,
            children: [
              TextField(
                maxLength: 24,
                autofocus: true,
                decoration: const InputDecoration(labelText: '다이어리 이름'),
                onChanged: (name) => value = name.trim(),
              ),
              if (canShare) ...[
                const Text('공개 범위'),
                const SizedBox(height: 6),
                SegmentedButton<String>(
                  showSelectedIcon: false,
                  segments: [
                    for (final entry in diaryVisibilities.entries)
                      ButtonSegment(value: entry.key, label: Text(entry.value)),
                  ],
                  selected: {visibility},
                  onSelectionChanged: (choice) =>
                      update(() => visibility = choice.first),
                ),
                const SizedBox(height: 6),
                const Text(
                  diaryVisibilityHelp,
                  style: TextStyle(fontSize: 12, height: 1.4),
                ),
              ],
            ],
          ),
        ),
        actions: [
          TextButton(
            onPressed: () => Navigator.pop(dialog),
            child: const Text('취소'),
          ),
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
    try {
      final book = await repository.createBook(title);
      if (canShare && visibility != 'private') {
        await const CollectorRepository().share(book, visibility);
      }
      await loadBooks();
      await openDiary(book);
    } catch (error) {
      notify(
        error.toString().contains('Not Found')
            ? '공유 서버가 아직 여러 다이어리를 지원하지 않아요. 서버를 최신 버전으로 다시 시작해야 해요.'
            : Api.errorMessage(error),
      );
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
        screen: 'diary_page_picker',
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
    final photo = asset['kind'] == 'photo';
    if (!model.add(
      photo
          ? NotebookRepository.polaroid(asset)
          : NotebookRepository.sticker(asset),
      photo: photo,
    )) {
      notify('이 화면에 더 붙일 수 없어요.');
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
          screen: 'sticker_create',
          builder: (_) => const StickerDialog(),
        );
        if (draft == null || !mounted) return;
        final choice = await showStudioDialog<Map<String, String>>(
          context: context,
          screen: 'goods_match',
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
      StudySession.instance.result('sticker_upload', true);
      pollJobs();
    } catch (e) {
      StudySession.instance.result(
        'sticker_upload',
        false,
        reason: 'upload_failed',
      );
      if (!mounted) return;
      setState(() {
        jobs.removeWhere((j) => j['id'] == uploadId);
        jobs.insert(0, {
          'id': uploadId,
          'name': stickerName,
          'state': 'failed',
          'message':
              '${Api.demo ? '사진 저장 실패' : '사진 전송 실패'} · ${Api.errorMessage(e)}',
        });
      });
      notify(
        Api.demo
            ? '사진을 저장하지 못했어요. 보물함에서 오류를 확인해 주세요.'
            : '사진을 보내지 못했어요. 에셋 화면에서 오류를 확인해 주세요.',
      );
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

  /// The 친구 screen, shown inside the app frame like the other tabs.
  static const friendsTab = 4;

  void navigate(int value) => setState(() => tab = value);

  Future<void> showFriends() async {
    try {
      final account = await Api.get('/auth/me');
      if (!mounted) return;
      if (account['kind'] == 'member') {
        // Go where the new thing is: the guestbook when only a note came.
        if (friendAlerts.notes > 0 && friendAlerts.requests == 0) {
          await Navigator.push(
            context,
            MaterialPageRoute(builder: (_) => const GuestbookPage()),
          );
        } else {
          friendAlerts.markRequestsSeen();
          // A tab, so the app's navigation stays on screen.
          navigate(friendsTab);
        }
        friendAlerts.check();
      } else {
        await showAccount();
      }
    } catch (failure) {
      if (mounted) notify(Api.errorMessage(failure));
    }
  }

  Future<void> showAccount() async {
    if (Api.demo) {
      await Navigator.push(
        context,
        MaterialPageRoute(
          settings: const RouteSettings(name: 'account'),
          builder: (_) => const DemoDataPage(community: true),
        ),
      );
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
          MaterialPageRoute(
            settings: const RouteSettings(name: 'account'),
            builder: (_) => const AccountPage(),
          ),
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
        await Navigator.push(
          context,
          MaterialPageRoute<void>(
            settings: const RouteSettings(name: 'login'),
            builder: (_) => const LoginPage(),
          ),
        );
      }
    } catch (e) {
      notify(e.toString().replaceFirst('Exception: ', ''));
    } finally {
      accountDialogOpen = false;
    }
  }

  @override
  Widget build(BuildContext context) {
    final selectedTab = tab;
    WidgetsBinding.instance.addPostFrameCallback((_) {
      if (mounted && tab == selectedTab) StudySession.instance.selectTab(tab);
    });
    return StudioShell(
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
      friendAlerts: friendAlerts.count,
      onHelp: () => PageGuide.instance.show(context, guidePage),
      body: (wide) => switch (tab) {
        0 => ListenableBuilder(
          listenable: notebook,
          builder: (_, _) => CabinetScreen(
            model: cabinet,
            books: [
              for (final book in books)
                book['id'] == repository.bookId
                    ? {
                        ...book,
                        'title': notebook.coverTitle,
                        'design': notebook.coverDesign,
                      }
                    : book,
            ],
            wide: wide,
            connected: health != null,
            assets: stickerAssets,
            polaroids: polaroidAssets,
            onOpenBook: openDiary,
            onNewBook: newDiary,
            onNewPolaroid: () => addPolaroid(toCabinet: true),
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
          books: books,
          onSelectBook: openDiary,
          onTitleChanged: (id, title) => setState(() {
            books = [
              for (final book in books)
                if (book['id'] == id)
                  {...book, 'title': title, 'design': notebook.coverDesign}
                else
                  book,
            ];
          }),
          onNewBook: newDiary,
          onClose: () => setState(() => bookOpen = false),
          onAssets: () => navigate(1),
        ),
        friendsTab => const CollectorFriends(),
        _ => BrowseNotebooks(wide: wide),
      },
    );
  }

  /// The screen the first-visit guide describes.
  String get guidePage => switch (tab) {
    0 => 'home',
    1 => 'treasure',
    2 => bookOpen ? 'diary.open' : 'diary',
    friendsTab => 'friends',
    _ => 'browse',
  };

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
        screen: 'goods_relink',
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

  /// Renames a sticker or polaroid in the treasure box.
  Future<void> _renameAsset(Map<String, dynamic> asset) async {
    var draft = asset['name'] as String? ?? '';
    final name = await showStudioDialog<String>(
      context: context,
      builder: (dialog) => AlertDialog(
        title: const Text('에셋 이름 바꾸기'),
        content: TextFormField(
          initialValue: draft,
          autofocus: true,
          maxLength: 60,
          decoration: const InputDecoration(labelText: '새 이름'),
          onChanged: (value) => draft = value,
        ),
        actions: [
          TextButton(
            onPressed: () => Navigator.pop(dialog),
            child: const Text('취소'),
          ),
          FilledButton(
            onPressed: () {
              if (draft.trim().isNotEmpty) Navigator.pop(dialog, draft.trim());
            },
            child: const Text('저장'),
          ),
        ],
      ),
    );
    if (name == null || name == asset['name'] || !mounted) return;
    try {
      await Api.post('/api/assets/${asset['id']}/rename', {'name': name});
      if (!mounted) return;
      setState(() {
        assets = [
          for (final row in assets)
            if (row['id'] == asset['id']) {...row, 'name': name} else row,
        ];
      });
      notify('이름을 바꿨어요.');
    } catch (error) {
      notify(Api.errorMessage(error));
    }
  }

  Future<void> showAsset(Map<String, dynamic> asset) async {
    final action = await showStudioDialog<String>(
      context: context,
      screen: 'treasure_detail',
      builder: (ctx) => AlertDialog(
        title: Text(asset['name']),
        content: SizedBox(
          width: 300,
          height: 340,
          child: Column(
            children: [
              Expanded(
                child: asset['kind'] == 'sticker'
                    ? StickerPreview(image: {'__gmAsset': asset['id']})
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
                if (asset['metadata']['goods']['product_image_asset']
                    case final String path when Api.demo)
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
              onPressed: () => Navigator.pop(ctx, 'rename'),
              icon: const Icon(Icons.drive_file_rename_outline, size: 18),
              label: const Text('이름 바꾸기'),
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
          OutlinedButton.icon(
            onPressed: () {
              Navigator.pop(ctx, 'attach_cabinet');
            },
            icon: const Icon(Icons.inventory_2_outlined, size: 17),
            label: const Text('금고에 붙이기'),
          ),
          FilledButton.icon(
            onPressed: () {
              Navigator.pop(ctx, 'attach_diary');
            },
            icon: const Icon(Icons.add, size: 17),
            label: const Text('다이어리에 붙이기'),
          ),
        ],
      ),
    );
    if (!mounted) return;
    if (action == 'attach_cabinet' || action == 'attach_diary') {
      await addAsset(asset, toCabinet: action == 'attach_cabinet');
      return;
    }
    if (action == 'relink') {
      await _relink(asset);
      return;
    }
    if (action == 'rename') {
      await _renameAsset(asset);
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
        screen: 'trash',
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

  Future<void> addPolaroid({bool toCabinet = false}) async {
    StudySession.instance.action('polaroid_import');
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
        if (toCabinet) {
          await addAsset(asset, toCabinet: true);
        } else {
          notify('폴라로이드를 내 보물함에 넣었어요.');
        }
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
                onChanged: (value) {
                  if (search.isEmpty || value.isEmpty) {
                    StudySession.instance.action(
                      value.isEmpty
                          ? 'treasure_search_clear'
                          : 'treasure_search',
                    );
                  }
                  setState(() => search = value);
                },
                decoration: const InputDecoration(
                  hintText: '내 에셋 찾기',
                  prefixIcon: Icon(Icons.search, size: 20),
                ),
              ),
            ),
            const SizedBox(width: 12),
            GuideTarget(
              id: 'treasure.create',
              child: FilledButton.icon(
                onPressed: libraryPolaroids ? addPolaroid : createSticker,
                icon: Icon(
                  libraryPolaroids ? Icons.add_a_photo_outlined : Icons.add,
                  size: 18,
                ),
                label: Text(libraryPolaroids ? '폴라로이드 추가' : '스티커 만들기'),
              ),
            ),
          ],
        ),
        const SizedBox(height: 14),
        Wrap(
          spacing: 10,
          runSpacing: 8,
          crossAxisAlignment: WrapCrossAlignment.center,
          children: [
            GuideTarget(
              id: 'treasure.tabs',
              child: SegmentedButton<bool>(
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
                onSelectionChanged: (value) {
                  StudySession.instance.action(
                    value.first ? 'treasure_polaroids' : 'treasure_stickers',
                  );
                  setState(() => libraryPolaroids = value.first);
                },
              ),
            ),
            DropdownButton<TreasureSort>(
              value: librarySort,
              underline: const SizedBox.shrink(),
              items: [
                for (final sort in TreasureSort.values)
                  DropdownMenuItem(value: sort, child: Text(sort.label)),
              ],
              onChanged: (value) {
                if (value != null) {
                  StudySession.instance.action('treasure_sort');
                  setState(() => librarySort = value);
                }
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
                    onSelected: (_) {
                      StudySession.instance.action('treasure_category');
                      setState(() => libraryCategory = option);
                    },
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
