"""Public server discovery address only. Never embed an access key in Pages."""
import json
import os
from pathlib import Path
from urllib.parse import urlsplit

address = os.getenv('GOODMORNING_API_URL', os.getenv('GOODMORNING_GPU_URL', '')).strip().rstrip('/')
if address:
    parsed = urlsplit(address)
    if '\\' in address or any(char.isspace() or ord(char) < 32 for char in address) or parsed.scheme != 'https' or not parsed.hostname or parsed.username is not None or parsed.password is not None or parsed.path or parsed.query or parsed.fragment:
        raise ValueError('The API URL must be an HTTPS origin without credentials or a path.')
target = Path(__file__).resolve().parents[2] / 'frontend/web/runtime-config.json'
target.write_text(json.dumps({'apiBase': address}), encoding='utf-8')
print('Wrote public API discovery configuration (no credentials).')
