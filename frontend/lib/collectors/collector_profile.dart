import 'package:material_ui/material_ui.dart';

import '../api.dart';
import 'collector_repository.dart';
import 'collector_screens.dart';

Future<void> openCollectorProfile(
  BuildContext context, {
  required String name,
  String? publicId,
}) => Navigator.push<void>(
  context,
  MaterialPageRoute(
    settings: const RouteSettings(name: 'collector_profile'),
    builder: (_) => _CollectorProfile(name: name, publicId: publicId),
  ),
);

class _CollectorProfile extends StatefulWidget {
  const _CollectorProfile({required this.name, this.publicId});

  final String name;
  final String? publicId;

  @override
  State<_CollectorProfile> createState() => _CollectorProfileState();
}

class _CollectorProfileState extends State<_CollectorProfile> {
  late Future<Map<String, dynamic>> _profile = _load();

  Future<Map<String, dynamic>> _load() async {
    final id = widget.publicId;
    if (id == null) return {'name': widget.name, 'diaries': []};
    return const CollectorRepository().profile(id);
  }

  @override
  Widget build(BuildContext context) => Scaffold(
    appBar: AppBar(title: const Text('수집가 소개')),
    body: Center(
      child: ConstrainedBox(
        constraints: const BoxConstraints(maxWidth: 620),
        child: FutureBuilder(
          future: _profile,
          builder: (context, result) {
            if (result.hasError) {
              return Center(
                child: Column(
                  mainAxisSize: MainAxisSize.min,
                  children: [
                    Text(Api.errorMessage(result.error!)),
                    TextButton(
                      onPressed: () => setState(() => _profile = _load()),
                      child: const Text('다시 시도'),
                    ),
                  ],
                ),
              );
            }
            if (!result.hasData) {
              return const Center(child: CircularProgressIndicator());
            }
            final name = result.data!['name'] as String;
            final diaries = result.data!['diaries'] as List;
            return ListView(
              padding: const EdgeInsets.all(24),
              children: [
                const CircleAvatar(
                  radius: 32,
                  child: Icon(Icons.person_outline, size: 36),
                ),
                const SizedBox(height: 14),
                Center(
                  child: Text(
                    name,
                    style: Theme.of(context).textTheme.headlineSmall,
                  ),
                ),
                const SizedBox(height: 28),
                if (widget.publicId != null) ...[
                  const Text('공개 다이어리'),
                  const SizedBox(height: 8),
                  if (diaries.isEmpty) const Text('훔쳐보기에 공개한 다이어리가 없어요.'),
                  for (final row in diaries)
                    Builder(
                      builder: (context) {
                        final card = CollectorCard(
                          widget.publicId!,
                          name,
                          row['title'],
                          row['reader_id'],
                        );
                        return CollectorCover(
                          card: card,
                          onOpen: () => openCollectorDiary(context, card),
                        );
                      },
                    ),
                ],
              ],
            );
          },
        ),
      ),
    ),
  );
}
