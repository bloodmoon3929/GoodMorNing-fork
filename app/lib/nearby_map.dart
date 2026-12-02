import 'dart:async';
import 'dart:convert';
import 'dart:js_interop';

import 'package:material_ui/material_ui.dart';
import 'package:web/web.dart' as web;

import 'api.dart';

class NearbyMap extends StatefulWidget {
  const NearbyMap({
    super.key,
    required this.latitude,
    required this.longitude,
    required this.groups,
    required this.selected,
    required this.onSelect,
    required this.onFailure,
  });

  final double latitude, longitude;
  final List<Map<String, Object?>> groups;
  final String? selected;
  final ValueChanged<String> onSelect;
  final VoidCallback onFailure;

  @override
  State<NearbyMap> createState() => _NearbyMapState();
}

class _NearbyMapState extends State<NearbyMap> {
  web.HTMLIFrameElement? _frame;
  late final JSFunction _listener;
  late final Timer _timeout;
  bool _initialized = false, _ready = false;

  @override
  void initState() {
    super.initState();
    _listener = _receive.toJS;
    web.window.addEventListener('message', _listener);
    _timeout = Timer(const Duration(seconds: 16), widget.onFailure);
  }

  void _receive(web.MessageEvent event) {
    if (!mounted ||
        event.origin != Uri.base.origin ||
        event.source != _frame?.contentWindow) {
      return;
    }
    final message = event.data.dartify();
    if (message is String) {
      if (message == 'nearby-map:initialized') {
        _initialized = true;
        _updateMap();
      } else if (message == 'nearby-map:ready') {
        _timeout.cancel();
        setState(() => _ready = true);
      } else if (message == 'nearby-map:failed') {
        _timeout.cancel();
        widget.onFailure();
      } else if (message.startsWith('nearby-map:selected:')) {
        widget.onSelect(message.substring('nearby-map:selected:'.length));
      }
    }
  }

  void _created(Object element) {
    if (!mounted) return;
    _frame = element as web.HTMLIFrameElement
      ..title = '근처 수집가 지도'
      ..style.border = '0'
      ..style.width = '100%'
      ..style.height = '100%'
      ..src = Api.staticUri('nearby/index.html').toString();
  }

  void _updateMap() {
    if (!_initialized) return;
    _frame?.contentWindow?.postMessage(
      jsonEncode({
        'center': [widget.longitude, widget.latitude],
        'groups': widget.groups,
        'selected': widget.selected,
      }).toJS,
      Uri.base.origin.toJS,
    );
  }

  @override
  void didUpdateWidget(covariant NearbyMap oldWidget) {
    super.didUpdateWidget(oldWidget);
    _updateMap();
  }

  @override
  void dispose() {
    web.window.removeEventListener('message', _listener);
    _timeout.cancel();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) => Column(
    crossAxisAlignment: CrossAxisAlignment.stretch,
    children: [
      if (!_ready) const LinearProgressIndicator(semanticsLabel: '지도 불러오는 중'),
      ClipRRect(
        borderRadius: BorderRadius.circular(20),
        child: AspectRatio(
          aspectRatio: 1,
          child: HtmlElementView.fromTagName(
            tagName: 'iframe',
            onElementCreated: _created,
          ),
        ),
      ),
    ],
  );
}
