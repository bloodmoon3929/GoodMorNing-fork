import 'package:material_ui/material_ui.dart';

import 'demo_album.dart';

/// The demonstration photo roll uses the same recent-items grid as a phone.
Future<Map<String, String>?> pickDemoPhoto(
  BuildContext context, {
  required VoidCallback onDevicePhotos,
}) => showModalBottomSheet<Map<String, String>>(
  context: context,
  useRootNavigator: true,
  isScrollControlled: true,
  showDragHandle: true,
  constraints: const BoxConstraints(maxWidth: 560),
  builder: (sheet) => SafeArea(
    top: false,
    child: FractionallySizedBox(
      heightFactor: .88,
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.stretch,
        children: [
          ListTile(
            title: const Text('더미 사진첩'),
            trailing: TextButton.icon(
              onPressed: () {
                Navigator.pop(sheet);
                onDevicePhotos();
              },
              icon: const Icon(Icons.photo_library_outlined),
              label: const Text('내 사진첩 사용'),
            ),
          ),
          const Padding(
            padding: EdgeInsets.fromLTRB(16, 4, 16, 10),
            child: Text('최근 항목'),
          ),
          Expanded(
            child: GridView.count(
              padding: const EdgeInsets.symmetric(horizontal: 6),
              crossAxisCount: 3,
              crossAxisSpacing: 3,
              mainAxisSpacing: 3,
              children: [
                for (final photo in demoAlbum) _photoTile(sheet, photo),
                for (var i = 1; i <= 12; i++)
                  _photoTile(sheet, {
                    'title': '일상 사진 $i',
                    'photo':
                        'assets/samples/gallery/gal_${i.toString().padLeft(2, '0')}.webp',
                  }),
              ],
            ),
          ),
        ],
      ),
    ),
  ),
);

Widget _photoTile(BuildContext context, Map<String, String> item) => Semantics(
  button: true,
  label: item['title'],
  onTap: () => Navigator.pop(context, item),
  excludeSemantics: true,
  child: GestureDetector(
    onTap: () => Navigator.pop(context, item),
    child: Image.asset(item['photo']!, fit: BoxFit.cover),
  ),
);
