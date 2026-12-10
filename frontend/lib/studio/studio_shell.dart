import 'package:material_ui/material_ui.dart';

import '../api.dart';

const studioInk = Color(0xff172842);
const studioAccent = Color(0xffae470a);
const studioBackground = Color(0xfff6f7fa);
const studioLine = Color(0xffe6e9ee);
const studioSelection = Color(0xfffff0e6);

const _tabs = ['홈', '내 보물함', '다이어리', '훔쳐보기'];
const _icons = ['house', 'teddy_bear', 'memo', 'bookmark'];

Widget studioEmoji(String name, {double size = 23}) => Image.asset(
  'assets/emoji/${name}_3d.png',
  width: size,
  height: size,
  excludeFromSemantics: true,
);

class StudioShell extends StatelessWidget {
  const StudioShell({
    super.key,
    required this.tab,
    required this.onNavigate,
    required this.onFriends,
    required this.onNearby,
    required this.onAccount,
    required this.accountLabel,
    required this.onReconnect,
    required this.connected,
    required this.loading,
    required this.nearbyActive,
    this.onHelp,
    this.friendAlerts = 0,
    required this.body,
  });

  final int tab;
  final ValueChanged<int> onNavigate;
  final VoidCallback onNearby, onAccount, onReconnect, onFriends;

  /// Replays the current screen's first-visit guide.
  final VoidCallback? onHelp;
  final bool nearbyActive, connected, loading;

  /// New friend requests and guestbook notes, shown as a badge on 친구.
  final int friendAlerts;
  final String accountLabel;
  final Widget Function(bool wide) body;

  Widget _logo() => InkWell(
    onTap: () => onNavigate(0),
    child: Image.asset(
      'assets/brand/logo.png',
      width: 118,
      semanticLabel: '굿모닝 홈',
    ),
  );

  Widget _toolbar(BuildContext context, {required bool wide}) {
    return Material(
      color: Colors.white,
      child: Padding(
        padding: EdgeInsets.fromLTRB(wide ? 24 : 12, 0, wide ? 24 : 2, 0),
        child: SizedBox(
          height: wide ? 60 : 52,
          child: Row(
            children: [
              if (wide)
                const Spacer()
              else
                Expanded(
                  child: Align(alignment: Alignment.centerLeft, child: _logo()),
                ),
              if (wide && Api.demo && connected)
                const Tooltip(message: '이 브라우저에만 저장돼요.', child: Text('시연용')),
              if (!connected)
                if (wide)
                  TextButton(
                    onPressed: loading ? null : onReconnect,
                    child: Text(loading ? '연결 중' : '다시 연결'),
                  )
                else
                  IconButton(
                    onPressed: loading ? null : onReconnect,
                    tooltip: loading ? '연결 중' : '다시 연결',
                    visualDensity: VisualDensity.compact,
                    icon: const Icon(Icons.refresh, size: 20),
                  ),
              if (onHelp != null)
                IconButton(
                  tooltip: '이 화면 안내 보기',
                  onPressed: onHelp,
                  icon: const Icon(Icons.help_outline, color: studioInk),
                ),
              IconButton(
                tooltip: Api.demo
                    ? '시연 레이더'
                    : nearbyActive
                    ? '위치 공유 중 · 설정'
                    : '근처 수집가',
                onPressed: onNearby,
                icon: Badge(
                  isLabelVisible: nearbyActive,
                  child: const Icon(Icons.radar, color: studioAccent),
                ),
              ),
              IconButton(
                tooltip: accountLabel,
                onPressed: onAccount,
                icon: studioEmoji('bust_in_silhouette'),
              ),
            ],
          ),
        ),
      ),
    );
  }

  @override
  Widget build(BuildContext context) => LayoutBuilder(
    builder: (context, constraints) {
      final wide = constraints.maxWidth >= 820;
      return Scaffold(
        body: SafeArea(
          child: Row(
            children: [
              if (wide)
                Container(
                  decoration: const BoxDecoration(
                    color: Colors.white,
                    border: Border(right: BorderSide(color: studioLine)),
                  ),
                  width: 176,
                  child: Column(
                    children: [
                      Padding(
                        padding: const EdgeInsets.all(19),
                        child: _logo(),
                      ),
                      for (var i = 0; i < _tabs.length; i++)
                        Padding(
                          padding: const EdgeInsets.symmetric(
                            horizontal: 10,
                            vertical: 2,
                          ),
                          child: Semantics(
                            selected: tab == i,
                            child: ListTile(
                              selected: tab == i,
                              selectedColor: studioAccent,
                              selectedTileColor: studioSelection,
                              shape: RoundedRectangleBorder(
                                borderRadius: BorderRadius.circular(10),
                              ),
                              leading: studioEmoji(_icons[i]),
                              title: Text(_tabs[i]),
                              onTap: () => onNavigate(i),
                            ),
                          ),
                        ),
                      Padding(
                        padding: const EdgeInsets.symmetric(horizontal: 10),
                        child: ListTile(
                          leading: ExcludeSemantics(
                            // The count is visual; the button keeps the name 친구.
                            child: Badge.count(
                              count: friendAlerts,
                              isLabelVisible: friendAlerts > 0,
                              child: const Icon(Icons.people_outline),
                            ),
                          ),
                          title: const Text('친구'),
                          selected: tab == 4,
                          selectedColor: studioAccent,
                          selectedTileColor: studioSelection,
                          shape: RoundedRectangleBorder(
                            borderRadius: BorderRadius.circular(10),
                          ),
                          onTap: onFriends,
                        ),
                      ),
                    ],
                  ),
                ),
              Expanded(
                child: Column(
                  children: [
                    _toolbar(context, wide: wide),
                    const Divider(height: 1, color: studioLine),
                    Expanded(
                      child: Center(
                        child: ConstrainedBox(
                          constraints: const BoxConstraints(maxWidth: 1360),
                          child: body(wide),
                        ),
                      ),
                    ),
                  ],
                ),
              ),
            ],
          ),
        ),
        bottomNavigationBar: wide
            ? null
            : NavigationBar(
                height: 62,
                backgroundColor: Colors.white,
                indicatorColor: studioSelection,
                selectedIndex: const [2, 0, 1, 4, 3][tab],
                onDestinationSelected: (index) {
                  if (index == 3) {
                    onFriends();
                  } else {
                    onNavigate(const [1, 2, 0, 0, 3][index]);
                  }
                },
                destinations: [
                  NavigationDestination(
                    icon: studioEmoji(_icons[1]),
                    label: _tabs[1],
                  ),
                  NavigationDestination(
                    icon: studioEmoji(_icons[2]),
                    label: _tabs[2],
                  ),
                  NavigationDestination(
                    icon: Transform.translate(
                      offset: const Offset(0, -7),
                      child: CircleAvatar(
                        radius: 20,
                        backgroundColor: studioSelection,
                        child: studioEmoji(_icons[0]),
                      ),
                    ),
                    label: _tabs[0],
                  ),
                  NavigationDestination(
                    icon: ExcludeSemantics(
                      child: Badge.count(
                        count: friendAlerts,
                        isLabelVisible: friendAlerts > 0,
                        child: const Icon(Icons.people_outline),
                      ),
                    ),
                    label: '친구',
                  ),
                  NavigationDestination(
                    icon: studioEmoji(_icons[3]),
                    label: _tabs[3],
                  ),
                ],
              ),
      );
    },
  );
}
