"""Persistent product administrators. Account IDs stay in an ignored local file."""
import json
import secrets
import threading
import time
from uuid import UUID

from fastapi import HTTPException
from . import db


class CatalogAccess:
    def __init__(self, path=None, clock=time.monotonic):
        self.path = path or db.data_dir() / 'catalog-admins.local.json'
        self.clock = clock
        self.lock = threading.RLock()
        self.pending = {}

    def members(self):
        if not self.path.exists():
            return set()
        try:
            value = json.loads(self.path.read_text(encoding='utf-8'))
            return {str(UUID(item)) for item in value['user_ids']}
        except (ValueError, KeyError, TypeError, OSError):
            raise HTTPException(503, '관리자 설정을 확인해 주세요.') from None

    def allowed(self, user):
        with self.lock:
            return str(user) in self.members()

    def request(self, user):
        with self.lock:
            now = self.clock()
            self.pending = {k: v for k, v in self.pending.items() if v[1] > now}
            for code, (ident, deadline) in self.pending.items():
                if ident == str(user):
                    return {'code': code, 'expires_in': max(1, int(deadline - now))}
            if len(self.pending) >= 40:
                raise HTTPException(429, '등록 대기 요청이 많아요. 잠시 후 다시 시도해 주세요.')
            code = secrets.token_hex(4).upper()
            while code in self.pending:
                code = secrets.token_hex(4).upper()
            self.pending[code] = (str(UUID(str(user))), now + 600)
            return {'code': code, 'expires_in': 600}

    def _write(self, members):
        self.path.parent.mkdir(parents=True, exist_ok=True)
        temporary = self.path.with_suffix('.tmp')
        temporary.write_text(json.dumps({'user_ids': sorted(members)}), encoding='utf-8')
        temporary.replace(self.path)

    def approve(self, code):
        with self.lock:
            entry = self.pending.get(code)
            if not entry or entry[1] <= self.clock():
                raise HTTPException(404, '등록 코드가 만료되었거나 일치하지 않아요.')
            self._write(self.members() | {entry[0]})
            del self.pending[code]

    def revoke_all(self):
        with self.lock:
            self._write(set())
            self.pending.clear()
