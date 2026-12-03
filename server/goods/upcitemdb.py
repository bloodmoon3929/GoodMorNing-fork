"""The free UPCitemdb lookup, reached via the isolated search gateway."""
from collections import OrderedDict, deque
import json
import threading
import time
from urllib.parse import urlsplit

import httpx

from .barcode import normalize
from .config import egress_proxy

ENDPOINT = 'https://api.upcitemdb.com/prod/trial/lookup'
SOURCE = 'UPCitemdb'
IMAGE_HOSTS = {
    'c1.neweggimages.com', 'i5.walmartimages.com', 'images10.newegg.com',
    'img.shop.com', 'tshop.r10s.com', 'www.entertainmentearth.com',
}


def photo_url(value):
    if not isinstance(value, str) or len(value) > 2048 or '\\' in value:
        return None
    if any(character.isspace() or ord(character) < 32 for character in value):
        return None
    try:
        url = urlsplit(value)
        if (url.scheme == 'https' and url.hostname in IMAGE_HOSTS
                and url.username is None and url.password is None
                and url.port in (None, 443) and url.path not in ('', '/')):
            return url._replace(fragment='').geturl()
    except ValueError:
        pass
    return None


def result(state, item=None):
    return {'state': state, 'item': item}


def fetch(digits, code):
    try:
        with httpx.stream('GET', ENDPOINT, params={'upc': digits},
                          headers={'Accept': 'application/json'},
                          proxy=egress_proxy(), trust_env=False,
                          follow_redirects=False, timeout=6) as response:
            if response.status_code == 429:
                return result('rate_limited')
            if response.status_code == 404:
                return result('not_found')
            response.raise_for_status()
            raw = bytearray()
            for chunk in response.iter_bytes():
                raw.extend(chunk)
                if len(raw) > 256 * 1024:
                    return result('unavailable')
        data = json.loads(raw)
        if not isinstance(data, dict) or data.get('code') != 'OK' or not isinstance(data.get('items'), list):
            return result('unavailable')
    except (httpx.HTTPError, ValueError, OSError, RuntimeError):
        return result('unavailable')

    for item in data['items']:
        if not isinstance(item, dict):
            continue
        for field in ('ean', 'upc', 'gtin'):
            value = item.get(field)
            if not isinstance(value, str) or not value:
                continue
            try:
                matches = normalize(value) == code
            except ValueError:
                matches = False
            if matches:
                break
        else:
            continue
        title = item.get('title')
        if isinstance(title, str) and title.strip():
            product = {
                'title': title.strip()[:300],
                'url': f'https://www.upcitemdb.com/upc/{value.strip()}',
                'source': SOURCE,
                'barcode': code,
            }
            images = item.get('images')
            if isinstance(images, list):
                for candidate in images:
                    photo = photo_url(candidate)
                    if photo:
                        product['product_image_url'] = photo
                        break
            return result('found', product)
    return result('not_found')


class Explorer:
    def __init__(self, transport=fetch, clock=time.monotonic):
        self.transport = transport
        self.clock = clock
        self.attempts = deque()
        self.cache = OrderedDict()
        self.lock = threading.Lock()
        self.retry_after = 0

    def lookup(self, digits):
        digits = digits.strip()
        code = normalize(digits)
        if len(digits) == 14 and digits.startswith('0'):
            digits = digits[2:] if digits.startswith('00') else digits[1:]
        if not self.lock.acquire(blocking=False):
            return result('rate_limited')
        try:
            now = self.clock()
            previous = self.cache.get(code)
            if previous and now - previous[0] < 600:
                self.cache.move_to_end(code)
                return {**previous[1], 'cached': True}
            while self.attempts and now - self.attempts[0] >= 86400:
                self.attempts.popleft()
            if (len(self.attempts) >= 100 or now < self.retry_after
                    or (self.attempts and now - self.attempts[-1] < 10)):
                return result('rate_limited')
            self.attempts.append(now)
            answer = self.transport(digits, code)
            if answer['state'] == 'rate_limited':
                self.retry_after = self.clock() + 60
            if answer['state'] in ('found', 'not_found'):
                self.cache[code] = (self.clock(), answer)
                self.cache.move_to_end(code)
                if len(self.cache) > 128:
                    self.cache.popitem(last=False)
            return {**answer, 'cached': False}
        finally:
            self.lock.release()
