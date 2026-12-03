"""Build a Linux API image from an explicit context without local runtime data."""
import argparse
from pathlib import Path
import shutil
import subprocess
import tempfile

ROOT = Path(__file__).resolve().parents[1]


def build(tag):
    with tempfile.TemporaryDirectory(prefix='goodmorning-api-') as staging:
        context = Path(staging)
        shutil.copytree(
            ROOT / 'server',
            context / 'server',
            ignore=shutil.ignore_patterns('__pycache__', 'test_*.py', '.*', '*.local.json', '*.key', '*.pyc'),
        )
        samples = context / 'app' / 'assets' / 'samples'
        samples.mkdir(parents=True)
        for path in (ROOT / 'app' / 'assets' / 'samples').iterdir():
            if path.suffix in ('.png', '.jpg') and path.is_file():
                shutil.copy2(path, samples)
        scripts = context / 'scripts'
        scripts.mkdir()
        shutil.copy2(ROOT / 'scripts' / 'setup_models.py', scripts)
        shutil.copy2(ROOT / 'containers' / 'api' / 'Dockerfile', context)
        subprocess.run(['docker', 'build', '--tag', tag, str(context)], check=True)


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--tag', default='goodmorning-api:local')
    build(parser.parse_args().tag)
