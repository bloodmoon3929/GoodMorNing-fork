"""Temporary browser access approved from the local owner console."""
from dataclasses import dataclass
from hashlib import sha256
import re
import secrets
import threading
import time

from fastapi import HTTPException, Request

PENDING_SECONDS = 5 * 60
APPROVED_SECONDS = 10 * 60
REMOTE_ROOT = '/api/admin/remote'
REMOTE_PATHS = frozenset(f'{REMOTE_ROOT}/{action}' for action in (
    'request', 'status', 'summary', 'query', 'close',
))


@dataclass
class Approval:
    code: str
    source: str
    deadline: float
    approved: bool = False


class Approvals:
    def __init__(self, clock=time.monotonic):
        self.clock = clock
        self.lock = threading.Lock()
        self.requests = {}

    @staticmethod
    def _key(token):
        return sha256(token.encode()).digest()

    def _purge(self):
        now = self.clock()
        self.requests = {key: item for key, item in self.requests.items()
                         if item.deadline > now}

    def create(self, source):
        with self.lock:
            self._purge()
            if len(self.requests) >= 40 or sum(
                not entry.approved and entry.source == source for entry in self.requests.values()
            ) >= 3:
                raise HTTPException(429, '대기 중인 요청이 많아요. 기존 요청을 취소하거나 잠시 후 다시 요청해 주세요.')
            token = secrets.token_urlsafe(32)
            codes = {entry.code for entry in self.requests.values()}
            code = secrets.token_hex(4).upper()
            while code in codes:
                code = secrets.token_hex(4).upper()
            self.requests[self._key(token)] = Approval(code, source, self.clock() + PENDING_SECONDS)
            return {'access': token, 'code': code, 'remaining_seconds': PENDING_SECONDS}

    def status(self, token):
        with self.lock:
            self._purge()
            entry = self.requests.get(self._key(token))
            if entry is None:
                return {'state': 'expired', 'remaining_seconds': 0}
            return {'state': 'approved' if entry.approved else 'pending',
                    'remaining_seconds': max(1, int(entry.deadline - self.clock()))}

    def authorize(self, token):
        if self.status(token)['state'] != 'approved':
            raise HTTPException(403, 'Windows PC에서 조회 승인을 받아 주세요.')

    def approve(self, code):
        with self.lock:
            self._purge()
            entry = next((entry for entry in self.requests.values()
                          if entry.code == code and not entry.approved), None)
            if entry is None:
                raise HTTPException(404, '유효한 대기 요청이 없어요. 외부 브라우저의 코드를 확인해 주세요.')
            entry.approved = True
            entry.deadline = self.clock() + APPROVED_SECONDS

    def counts(self):
        with self.lock:
            self._purge()
            active = sum(entry.approved for entry in self.requests.values())
            return {'pending': len(self.requests) - active, 'active': active}

    def close(self, token):
        with self.lock:
            self.requests.pop(self._key(token), None)

    def revoke_all(self):
        with self.lock:
            self.requests.clear()


def remote_origin(request: Request, allowed_origins):
    origin = request.headers.get('origin', '')
    if not origin.startswith('https://') or origin not in allowed_origins:
        raise HTTPException(403, '굿모닝 공개 웹의 관리자 화면에서 요청해 주세요.')


def remote_token(request: Request):
    header = request.headers.get('authorization', '')
    match = re.fullmatch(r'Bearer ([A-Za-z0-9_-]{43})', header)
    if not match:
        raise HTTPException(403, '현재 브라우저에서 조회 승인을 요청해 주세요.')
    return match[1]
