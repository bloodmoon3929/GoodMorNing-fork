"""Give executable bundles content-based URLs to avoid mixed cached releases."""
import hashlib
import json
import os
from pathlib import Path

root = Path(__file__).resolve().parent.parent / 'app/build/web'
main = (root / 'main.dart.js').read_bytes()
release = hashlib.sha256(main)
for name in ('reference/index.html', 'reference/diary_bridge.js', 'scene/scene.js', 'auth/callback.js', 'goods-input.js'):
for name in (
    'reference/index.html', 'reference/diary_bridge.js', 'scene/scene.js', 'auth/callback.js',
    'nearby/index.html', 'nearby/nearby-map.js', 'nearby/nearby-map.css',
):
    source = root / name
    if source.exists():
        release.update(source.read_bytes())
revision = release.hexdigest()[:16]
main_name = f'main.{revision}.dart.js'
(root / main_name).write_bytes(main)
bootstrap = (root / 'flutter_bootstrap.js').read_text(encoding='utf-8')
bootstrap = bootstrap.replace('"main.dart.js"', json.dumps(main_name))
bootstrap_name = f'flutter_bootstrap.{hashlib.sha256(bootstrap.encode()).hexdigest()[:16]}.js'
(root / bootstrap_name).write_text(bootstrap, encoding='utf-8')
index = (root / 'index.html').read_text(encoding='utf-8')
index = index.replace("'flutter_bootstrap.js'", repr(bootstrap_name))
goods_input = (root / 'goods-input.js').read_bytes()
goods_input_name = f'goods-input.{hashlib.sha256(goods_input).hexdigest()[:16]}.js'
(root / goods_input_name).write_bytes(goods_input)
index = index.replace('"goods-input.js"', f'"{goods_input_name}"')
map_page = root / 'nearby/index.html'
map_index = map_page.read_text(encoding='utf-8')
for filename in ('nearby-map.js', 'nearby-map.css'):
    asset = map_page.with_name(filename)
    content = asset.read_bytes()
    name = f'{asset.stem}.{hashlib.sha256(content).hexdigest()[:16]}{asset.suffix}'
    asset.with_name(name).write_bytes(content)
    map_index = map_index.replace(f'"{filename}"', f'"{name}"')
map_page.write_text(map_index, encoding='utf-8')
index = index.replace('<html lang="ko">', f'<html lang="ko" data-build="{revision}">')
(root / 'index.html').write_text(index, encoding='utf-8')
(root / 'build-info.json').write_text(json.dumps({'revision': revision, 'commit': os.getenv('GITHUB_SHA', 'local')}), encoding='utf-8')
bridge = root / 'reference/diary_bridge.js'
if bridge.exists():
    bridge_name = f'diary_bridge.{hashlib.sha256(bridge.read_bytes()).hexdigest()[:16]}.js'
    (bridge.parent / bridge_name).write_bytes(bridge.read_bytes())
    reference = bridge.parent / 'index.html'
    reference.write_text(reference.read_text(encoding='utf-8').replace('./diary_bridge.js', './'+bridge_name), encoding='utf-8')
callback = root / 'auth/callback.js'
if callback.exists():
    callback_name = f'callback.{hashlib.sha256(callback.read_bytes()).hexdigest()[:16]}.js'
    (callback.parent / callback_name).write_bytes(callback.read_bytes())
    for provider in ('google', 'kakao', 'naver'):
        page = callback.parent / (provider+'.html')
        page.write_text(page.read_text(encoding='utf-8').replace('src="callback.js"', f'src="{callback_name}"'), encoding='utf-8')
print(f'Published immutable JavaScript bundles: {revision}')
