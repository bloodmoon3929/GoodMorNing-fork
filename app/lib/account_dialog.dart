import 'package:material_ui/material_ui.dart';

import 'account_page.dart';
import 'api.dart';

class LoginPage extends StatefulWidget {
  const LoginPage({super.key});

  @override
  State<LoginPage> createState() => _LoginPageState();
}

class _LoginPageState extends State<LoginPage> {
  Map<String, dynamic>? providers, legal;
  bool loading = true;
  String? pending, error;

  @override
  void initState() {
    super.initState();
    load();
  }

  Future<void> load() async {
    setState(() {
      loading = true;
      error = null;
    });
    try {
      await Api.autoConnect();
      final values = await Future.wait([
        Api.get('/auth/providers'),
        Api.get('/auth/legal'),
      ]);
      if (!mounted) return;
      setState(() {
        providers = Map<String, dynamic>.from(values[0]);
        legal = Map<String, dynamic>.from(values[1]);
        loading = false;
      });
    } catch (failure) {
      if (!mounted) return;
      setState(() {
        loading = false;
        error = Api.errorMessage(failure);
      });
    }
  }

  Future<void> login(String provider) async {
    setState(() {
      pending = provider;
      error = null;
    });
    try {
      await Api.socialLogin(provider);
    } catch (failure) {
      if (!mounted) return;
      setState(() {
        pending = null;
        error = Api.errorMessage(failure);
      });
    }
  }

  Widget artwork(String name, {double? height, double? width}) => Image.asset(
    'assets/brand/$name.png',
    height: height,
    width: width,
    fit: BoxFit.contain,
    excludeFromSemantics: true,
  );

  Widget providerButton(
    String provider,
    String label,
    Color color,
    Widget icon,
  ) {
    final enabled = providers?[provider]?['enabled'] == true;
    return Expanded(
      child: Column(
        children: [
          IconButton(
            tooltip: enabled ? '$label 로그인' : '$label 로그인 준비 중',
            style: IconButton.styleFrom(
              backgroundColor: color,
              foregroundColor: Colors.black87,
              minimumSize: const Size(48, 48),
              side: const BorderSide(color: Color(0x22000000)),
            ),
            onPressed: enabled && pending == null
                ? () => login(provider)
                : null,
            icon: icon,
          ),
          const SizedBox(height: 6),
          Text(label),
        ],
      ),
    );
  }

  @override
  Widget build(BuildContext context) => Scaffold(
    backgroundColor: const Color(0xfffff4ea),
    appBar: AppBar(backgroundColor: Colors.transparent),
    body: SafeArea(
      child: Center(
        child: SingleChildScrollView(
          padding: const EdgeInsets.fromLTRB(16, 8, 16, 24),
          child: Container(
            constraints: const BoxConstraints(maxWidth: 400),
            padding: const EdgeInsets.all(22),
            decoration: BoxDecoration(
              color: Colors.white,
              border: Border.all(color: const Color(0xfff0dfce)),
              borderRadius: BorderRadius.circular(24),
            ),
            child: Column(
              mainAxisSize: MainAxisSize.min,
              children: [
                Row(
                  children: [
                    for (final sticker in ['gacha', 'kuji', 'itabag'])
                      Expanded(child: artwork(sticker, height: 70)),
                  ],
                ),
                const SizedBox(height: 14),
                Image.asset(
                  'assets/brand/logo.png',
                  width: 252,
                  semanticLabel: '굿즈 모으는 닝겐들',
                ),
                artwork('hero', height: 112),
                const SizedBox(height: 14),
                Text(
                  'SNS로 모으러 가기',
                  style: Theme.of(context).textTheme.titleMedium,
                ),
                const SizedBox(height: 16),
                if (loading || pending != null) const LinearProgressIndicator(),
                Row(
                  children: [
                    providerButton(
                      'kakao',
                      '카카오',
                      const Color(0xfffee500),
                      const Icon(Icons.chat_bubble_rounded),
                    ),
                    providerButton(
                      'naver',
                      '네이버',
                      const Color(0xff03c75a),
                      const Text(
                        'N',
                        style: TextStyle(
                          color: Colors.white,
                          fontWeight: FontWeight.w900,
                        ),
                      ),
                    ),
                    providerButton(
                      'google',
                      'Google',
                      Colors.white,
                      const Text(
                        'G',
                        style: TextStyle(
                          color: Color(0xff4285f4),
                          fontWeight: FontWeight.w900,
                        ),
                      ),
                    ),
                  ],
                ),
                if (error != null) ...[
                  const SizedBox(height: 10),
                  Text(error!, textAlign: TextAlign.center),
                  if (providers == null)
                    TextButton(onPressed: load, child: const Text('다시 시도')),
                ],
                const SizedBox(height: 12),
                TextButton(
                  onPressed: pending != null
                      ? null
                      : () => Navigator.pop(context),
                  child: const Text('로그인 없이 모아보기'),
                ),
                if (legal case final Map<String, dynamic> documents)
                  Wrap(
                    alignment: WrapAlignment.center,
                    children: [
                      for (final (label, privacy) in [
                        ('이용약관', false),
                        ('개인정보 처리방침', true),
                      ])
                        TextButton(
                          onPressed: () => Navigator.push(
                            context,
                            MaterialPageRoute<void>(
                              builder: (_) =>
                                  LegalPage(legal: documents, privacy: privacy),
                            ),
                          ),
                          child: Text(label),
                        ),
                    ],
                  ),
              ],
            ),
          ),
        ),
      ),
    ),
  );
}
