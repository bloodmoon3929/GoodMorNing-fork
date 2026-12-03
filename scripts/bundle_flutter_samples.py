"""Bundle the checked-out sample thumbnails for the Flutter Pages build."""
import base64
import json
import re
from pathlib import Path
from shutil import copyfile

root = Path(__file__).resolve().parents[1]
dest = root / 'app/assets/samples'
copyfile(root / 'server/goods/barcode_products.json', dest / 'barcodes.json')
for name, ident in (
    ('pochita', 'pochita'),
    ('dimoo', '2026_11_24_08_15'),
    ('rabbit', '2026_11_24_08_16'),
):
    copyfile(root / 'sticker-engine/assets' / ident / 'sticker.png', dest / f'{name}.png')

# Preserve original reference photographs as static assets without shipping
# the prototype HTML or any of its runtime scripts.
source = (root / 'prototype/index.html').read_text(encoding='utf-8')
previews = json.loads(re.search(
    r'<script id="rendered-previews" type="application/json">(.*?)</script>',
    source,
    re.S,
).group(1))
for name in ('theater', 'photozone'):
    (_, encoded) = previews[f'photo-{name}'].split(',', 1)
    (dest / f'{name}.jpg').write_bytes(base64.b64decode(encoded, validate=True))
