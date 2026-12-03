FROM python:3.12-slim-bookworm

ENV PYTHONUNBUFFERED=1 PYTHONDONTWRITEBYTECODE=1 GOODMORNING_DATA=/var/lib/goodmorning
WORKDIR /srv/goodmorning
COPY server/requirements.txt /tmp/goodmorning-requirements.txt
RUN pip install --no-cache-dir -r /tmp/goodmorning-requirements.txt \
    && mkdir -p /var/lib/goodmorning \
    && chown 10001:10001 /var/lib/goodmorning
COPY server /srv/goodmorning/server
COPY app/assets/samples /srv/goodmorning/app/assets/samples
COPY scripts/*.py /srv/goodmorning/scripts/

USER 10001:10001
EXPOSE 8787
CMD ["python", "-m", "uvicorn", "server.app:app", "--host", "0.0.0.0", "--port", "8787", "--no-access-log"]
