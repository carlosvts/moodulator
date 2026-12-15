"""US4: exceções por categoria, todas sob MoodulatorError (SC-004)."""

import pytest

import moodulator as md

from conftest import REPO

CATEGORIES = [md.FileError, md.FormatError, md.DeviceError, md.BpmUnknownError, md.InvalidOptionError]


def test_hierarchy():
    assert issubclass(md.MoodulatorError, Exception)
    for exc in CATEGORIES:
        assert issubclass(exc, md.MoodulatorError), exc


def test_missing_file_is_file_error():
    with pytest.raises(md.FileError) as e:
        md.Player.open("/nao/existe.mp3")
    assert str(e.value)


def test_not_audio_is_format_error():
    with pytest.raises(md.FormatError) as e:
        md.Player.open(str(REPO / "Cargo.toml"))
    assert str(e.value)


def test_invalid_option():
    with pytest.raises(md.InvalidOptionError) as e:
        md.Player.open_with(str(REPO / "Cargo.toml"), md.PlayerOptions(max_volume=10.0))
    assert "max_volume" in str(e.value)
    with pytest.raises(md.InvalidOptionError):
        md.Player.open_with(str(REPO / "Cargo.toml"), md.PlayerOptions(bpm=-1))


def test_base_catches_everything():
    with pytest.raises(md.MoodulatorError):
        md.Player.open("/nao/existe.mp3")


def test_bpm_unknown(player):
    before = player.status().state
    with pytest.raises(md.BpmUnknownError):
        player.set_bpm(120)
    assert player.status().state == before
