"""The Windows Docker launcher must not expose credentials or stop other apps."""
import sys
from pathlib import Path
from unittest.mock import patch

import pytest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import docker_api


def test_start_uses_loopback_and_environment_only():
    with patch.object(docker_api, 'read_key', return_value='fixture-password'), \
            patch.object(docker_api, 'stop') as stop, patch.object(docker_api, 'run') as run:
        docker_api.invoke('start', port=8787)
    arguments, environment = run.call_args.args
    assert 'fixture-password' not in ' '.join(arguments)
    assert 'fixture-password' in environment['GOODMORNING_V2_DATABASE_URL']
    assert '127.0.0.1:8787:8787' in arguments
    assert '--cap-drop=ALL' in arguments and '--security-opt=no-new-privileges' in arguments
    assert '--read-only' in arguments
    assert 'GOODMORNING_LEGACY_DATABASE_URL' not in arguments
    stop.assert_called_once()


def test_import_gets_owner_credentials_without_publishing_a_port():
    with patch.object(docker_api, 'read_key', return_value='fixture-password'), \
            patch.object(docker_api, 'run') as run:
        docker_api.invoke('import-legacy', apply=True)
    arguments, environment = run.call_args.args
    assert '-p' not in arguments and '--rm' in arguments and '--apply' in arguments
    assert environment['GOODMORNING_LEGACY_DATABASE_URL'].endswith('/goodmorning')
    assert environment['GOODMORNING_V2_DATABASE_URL'].endswith('/goodmorning_v2')
    assert 'fixture-password' not in ' '.join(arguments)


def test_stop_rejects_unmanaged_container():
    with patch.object(docker_api, 'container_id', return_value='fixture-container'), \
            patch.object(docker_api, 'run', return_value='another-app') as run:
        with pytest.raises(RuntimeError, match='unmanaged'):
            docker_api.stop()
    assert len(run.call_args_list) == 1
    assert run.call_args.args[0][0] == 'inspect'


def test_stop_never_removes_data_volumes():
    with patch.object(docker_api, 'container_id', return_value='fixture-container'), \
            patch.object(docker_api, 'run', return_value='windows-api') as run:
        docker_api.stop()
    commands = [call.args[0] for call in run.call_args_list]
    assert commands[1] == ['stop', '--time', '20', 'fixture-container']
    assert commands[2] == ['rm', 'fixture-container']
