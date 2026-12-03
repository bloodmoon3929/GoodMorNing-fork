"""Run the Rust API in Docker Desktop; the GPU worker stays on Windows.

Credentials are inherited as environment variables, never command arguments.
Only the API's loopback port is published. Existing PostgreSQL and data are reused.
"""
import argparse
import hashlib
import os
import subprocess
import sys
from urllib.parse import quote

from v2_database import ROOT, DATA, docker, read_key

IMAGE = 'goodmorning-api:local'
CONTAINER = 'goodmorning-api'
LABEL = 'goodmorning.managed=windows-api'


def run(arguments, env=None, capture=False):
    result = subprocess.run([docker(), *arguments], cwd=ROOT, env=env,
                            stdout=subprocess.PIPE if capture else None,
                            stderr=subprocess.PIPE if capture else None, text=True)
    if result.returncode:
        raise RuntimeError('Docker API command failed; inspect local logs.')
    return result.stdout.strip() if capture else None


def source_fingerprint():
    roots = ['backend/api/src', 'backend/api/Cargo.toml', 'backend/api/Cargo.lock',
             'backend/containers/api/Dockerfile', 'backend/containers/api/Dockerfile.dockerignore',
             'backend/db/migrations', 'backend/db/grants.sql', 'frontend/assets/samples',
             'backend/server/goods/barcode_products.json', 'docs/TERMS.md', 'docs/PRIVACY.md']
    digest = hashlib.sha256()
    for name in roots:
        path = ROOT / name
        for file in sorted(path.rglob('*')) if path.is_dir() else [path]:
            if file.is_file():
                digest.update(file.relative_to(ROOT).as_posix().encode())
                digest.update(file.read_bytes())
    return digest.hexdigest()


def build():
    fingerprint = source_fingerprint()
    result = subprocess.run([docker(), 'image', 'inspect', '--format',
                             '{{index .Config.Labels "goodmorning.source"}}', IMAGE],
                            capture_output=True, text=True)
    if result.returncode == 0 and result.stdout.strip() == fingerprint:
        print('Docker API image is current.')
        return
    run(['build', '-f', 'backend/containers/api/Dockerfile', '--label',
         'goodmorning.source=' + fingerprint, '-t', IMAGE, '.'])


def database_url(role):
    user, key, database = ('goodmorning_v2_api', 'postgres-v2-api.key', 'goodmorning_v2')
    if role in ('admin', 'legacy'):
        user, key = 'goodmorning', 'postgres.key'
    if role == 'legacy':
        database = 'goodmorning'
    port = os.getenv('GOODMORNING_DATABASE_PORT', '55432')
    return f'postgres://{user}:{quote(read_key(key), safe="")}@host.docker.internal:{port}/{database}'


def environment(role, legacy=False):
    env = {**os.environ, 'GOODMORNING_V2_DATABASE_URL': database_url(role),
           'GOODMORNING_ML_WORKER_URL': 'http://host.docker.internal:8789',
           'GOODMORNING_SEARCH_SERVICE_URL': 'http://host.docker.internal:8788',
           'GOODMORNING_FRONTEND_ORIGINS': os.getenv('GOODMORNING_FRONTEND_ORIGINS', 'https://niraaah.github.io')}
    names = ['GOODMORNING_V2_DATABASE_URL', 'GOODMORNING_ML_WORKER_URL',
             'GOODMORNING_SEARCH_SERVICE_URL', 'GOODMORNING_FRONTEND_ORIGINS']
    if legacy:
        env['GOODMORNING_LEGACY_DATABASE_URL'] = database_url('legacy')
        names.append('GOODMORNING_LEGACY_DATABASE_URL')
    arguments = [part for name in names for part in ('--env', name)]
    return env, arguments


def container_id():
    return run(['ps', '-a', '--filter', 'name=^/' + CONTAINER + '$', '--format', '{{.ID}}'], capture=True)


def stop():
    ident = container_id()
    if not ident:
        return
    managed = run(['inspect', '--format', '{{index .Config.Labels "goodmorning.managed"}}', ident], capture=True)
    if managed != 'windows-api':
        raise RuntimeError('Refusing to stop an unmanaged container.')
    run(['stop', '--time', '20', ident], capture=True)
    run(['rm', ident], capture=True)
    print('Docker API stopped; database and files preserved.')


def invoke(action, apply=False, port=8787):
    role = 'api' if action == 'start' else 'admin'
    env, arguments = environment(role, action == 'import-legacy')
    options = ['run', '--cap-drop=ALL', '--security-opt=no-new-privileges', '--read-only',
               '--tmpfs', '/tmp:rw,noexec,nosuid,size=64m', '--mount',
               f'type=bind,source={DATA},target=/var/lib/goodmorning', *arguments]
    command = ['goodmorning-api']
    if action == 'start':
        stop()
        options += ['-d', '--name', CONTAINER, '--label', LABEL, '--restart=unless-stopped',
                    '-p', f'127.0.0.1:{port}:8787']
    else:
        options += ['--rm']
        command += [action]
    if apply:
        command += ['--apply']
    run([*options, IMAGE, *command], env, capture=action == 'start')
    if action == 'start':
        print('Docker API started on Windows loopback port', port)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('action', choices=['build', 'start', 'stop', 'migrate', 'import-legacy'])
    parser.add_argument('--apply', action='store_true')
    parser.add_argument('--port', type=int, default=8787)
    args = parser.parse_args()
    if args.apply and args.action != 'import-legacy':
        parser.error('--apply is only for import-legacy')
    if args.action == 'build':
        build()
    elif args.action == 'stop':
        stop()
    else:
        invoke(args.action, args.apply, args.port)


if __name__ == '__main__':
    try:
        main()
    except Exception as error:
        print('Docker API operation failed:', type(error).__name__, '(private values not printed).')
        sys.exit(1)
