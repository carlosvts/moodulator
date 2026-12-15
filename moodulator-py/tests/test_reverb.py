"""Reverb (spec 008): set_reverb, opções e status."""

import time

import pytest

import moodulator as md


def settle(seconds=0.3):
    time.sleep(seconds)


def test_options_defaults_and_validation():
    o = md.PlayerOptions()
    assert o.reverb == 0.0
    assert "reverb=0.0" in repr(o)
    for bad in (1.5, -0.1, float("nan"), float("inf")):
        with pytest.raises(md.InvalidOptionError):
            md.Player.open_with("musics/i-wish-you-love.mp3", md.PlayerOptions(reverb=bad))


def test_set_reverb_ramps_and_reports(player):
    player.play()
    player.set_reverb(0.7)
    settle()
    s = player.status()
    assert s.reverb_target == pytest.approx(0.7)
    assert s.reverb == pytest.approx(0.7)
    player.set_reverb(0)  # int aceito
    settle()
    assert player.status().reverb == 0.0


def test_out_of_range_is_clamped_and_counted(player):
    player.play()
    for _ in range(10):
        player.set_reverb(5.0)
    player.set_reverb(float("nan"))
    settle()
    s = player.status()
    assert s.reverb_target == 1.0
    assert s.reverb_clamps == 11
    player.set_reverb(-3)
    assert player.status().reverb_target == 0.0


def test_initial_reverb_from_options():
    from conftest import open_or_skip

    p = open_or_skip(reverb=0.4)
    try:
        s = p.status()
        assert s.reverb_target == pytest.approx(0.4)
        assert s.reverb == pytest.approx(0.4)  # já antes do primeiro callback
    finally:
        p.stop()


def test_wrong_type_is_type_error(player):
    with pytest.raises(TypeError):
        player.set_reverb("muito")
