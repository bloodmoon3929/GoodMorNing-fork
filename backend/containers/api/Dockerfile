FROM python:3.12-slim-bookworm

ENV PYTHONUNBUFFERED=1 PYTHONDONTWRITEBYTECODE=1 GOODMORNING_DATA=/var/lib/goodmorning
# Mirrors the repository layout; commands run from backend/ (server.*, scripts/).
WORKDIR /srv/goodmorning/backend
COPY backend/server/requirements.txt /tmp/goodmorning-requirements.txt
RUN pip install --no-cache-dir -r /tmp/goodmorning-requirements.txt     && mkdir -p /var/lib/goodmorning     && chown 10001:10001 /var/lib/goodmorning
COPY backend/server /srv/goodmorning/backend/server
COPY backend/scripts /srv/goodmorning/backend/scripts
COPY backend/db/legacy /srv/goodmorning/backend/db/legacy
COPY frontend/assets /srv/goodmorning/frontend/assets

USER 10001:10001
EXPOSE 8787
CMD ["python", "-m", "uvicorn", "server.app:app", "--host", "0.0.0.0", "--port", "8787", "--no-access-log"]
