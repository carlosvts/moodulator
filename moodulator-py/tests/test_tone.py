"""Timbre (spec 006): set_tone/set_resonance, opções e status."""

import math
import time

import pytest

import moodulator as md


def settle(seconds=0.3):
    time.sleep(seconds)


def test_options_defaults_and_validation():
    o = md.PlayerOptions()
    assert o.tone == 0.0
    assert o.resonance == pytest.approx(1 / math.sqrt(2))
    assert "tone=0.0" in repr(o)
    for bad in (dict(tone=2.0), dict(tone=float("nan")), dict(resonance=0.5), dict(resonance=5.0)):
        with pytest.raises(md.InvalidOptionError):
            md.Player.open_with("musics/i-wish-you-love.mp3", md.PlayerOptions(**bad))


def test_set_tone_ramps_and_reports(player):
    player.play()
    player.set_tone(-0.8)
    settle()
    s = player.status()
    assert s.tone_target == pytest.approx(-0.8)
    assert s.tone == pytest.approx(-0.8)
    player.set_tone(0)  # int aceito
    settle()
    assert player.status().tone == 0.0


def test_out_of_range_is_clamped_and_counted(player):
    player.play()
    for _ in range(10):
        player.set_tone(5.0)
        player.set_resonance(-3.0)
    player.set_tone(float("nan"))
    player.set_resonance(float("inf"))
    settle()
    s = player.status()
    assert s.tone_target == 1.0
    assert s.resonance == pytest.approx(1 / math.sqrt(2))
    assert s.tone_clamps == 11
    assert s.resonance_clamps == 11


def test_resonance_range(player):
    player.set_resonance(4.0)
    assert player.status().resonance == 4.0
    player.set_resonance(2)
    assert player.status().resonance == 2.0


def test_initial_tone_from_options():
    from conftest import open_or_skip

    p = open_or_skip(tone=-0.5, resonance=2.0)
    try:
        s = p.status()
        assert s.tone_target == -0.5 and s.resonance == 2.0
        assert s.tone == -0.5  # já antes do primeiro callback
    finally:
        p.stop()


def test_wrong_type_is_type_error(player):
    with pytest.raises(TypeError):
        player.set_tone("alto")
