"""Build a Linux API image from an explicit context without local runtime data."""
import argparse
from pathlib import Path
import shutil
import subprocess
import tempfile

ROOT = Path(__file__).resolve().parents[2]  # repository root


def build(tag):
    with tempfile.TemporaryDirectory(prefix='goodmorning-api-') as staging:
        context = Path(staging)
        # The image mirrors the repository layout (backend/, frontend/, db/)
        # because the server finds the repository root two levels above it.
        shutil.copytree(
            ROOT / 'backend' / 'server',
            context / 'backend' / 'server',
            ignore=shutil.ignore_patterns('__pycache__', 'test_*.py', '.*', '*.local.json', '*.key', '*.pyc'),
        )
        shutil.copytree(ROOT / 'backend' / 'db' / 'legacy', context / 'backend' / 'db' / 'legacy')
        samples = context / 'frontend' / 'assets' / 'samples'
        samples.mkdir(parents=True)
        for path in (ROOT / 'frontend' / 'assets' / 'samples').iterdir():
            if path.suffix in ('.png', '.jpg') and path.is_file():
                shutil.copy2(path, samples)
        fonts = context / 'frontend' / 'assets' / 'fonts'
        fonts.mkdir(parents=True)
        for name in ('NanumGgocNaeEum.ttf', 'LICENSE-Nanum.txt'):
            shutil.copy2(ROOT / 'frontend' / 'assets' / 'fonts' / name, fonts)
        scripts = context / 'backend' / 'scripts'
        scripts.mkdir(parents=True)
        shutil.copy2(ROOT / 'backend' / 'scripts' / 'setup_models.py', scripts)
        shutil.copy2(ROOT / 'backend' / 'containers' / 'api' / 'Dockerfile', context)
        subprocess.run(['docker', 'build', '--tag', tag, str(context)], check=True)


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--tag', default='goodmorning-api:local')
    build(parser.parse_args().tag)
