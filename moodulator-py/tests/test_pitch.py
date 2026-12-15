"""Pitch shift (spec 007): set_pitch, opções, status e regra de conflito."""

import time

import pytest

import moodulator as md


def settle(seconds=0.3):
    time.sleep(seconds)


def test_options_defaults_and_validation():
    o = md.PlayerOptions()
    assert o.pitch == 1.0
    assert "pitch=1.0" in repr(o)
    for bad in (3.0, 0.1, float("nan"), float("inf")):
        with pytest.raises(md.InvalidOptionError):
            md.Player.open_with("musics/i-wish-you-love.mp3", md.PlayerOptions(pitch=bad))


def test_set_pitch_ramps_and_reports(player):
    player.play()
    player.set_pitch(1.5)
    settle()
    s = player.status()
    assert s.pitch_target == pytest.approx(1.5)
    assert s.pitch == pytest.approx(1.5)
    assert s.speed == 1.0  # o tom não muda a velocidade
    player.set_pitch(1)  # int aceito
    settle()
    assert player.status().pitch == 1.0


def test_out_of_range_is_clamped_and_counted(player):
    player.play()
    for _ in range(10):
        player.set_pitch(9.0)
    player.set_pitch(float("nan"))
    settle()
    s = player.status()
    assert s.pitch_target == 2.0
    assert s.pitch_clamps == 11
    player.set_pitch(0.01)
    assert player.status().pitch_target == 0.5


def test_speed_wins_conflict(player):
    player.play()
    player.set_pitch(2.0)
    player.set_speed(0.25)
    settle()
    s = player.status()
    assert s.pitch_target == 2.0
    assert s.speed == 0.25
    assert s.pitch == pytest.approx(1.0)
    player.set_speed(1.0)
    settle()
    assert player.status().pitch == pytest.approx(2.0)


def test_initial_pitch_from_options():
    from conftest import open_or_skip

    p = open_or_skip(pitch=0.5)
    try:
        s = p.status()
        assert s.pitch_target == 0.5
        assert s.pitch == 0.5
    finally:
        p.stop()


def test_wrong_type_is_type_error(player):
    with pytest.raises(TypeError):
        player.set_pitch("alto")
