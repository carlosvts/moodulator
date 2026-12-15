"""Compressão e limitador (spec 009): set_compression, opções e status."""

import time

import pytest

import moodulator as md


def settle(seconds=0.3):
    time.sleep(seconds)


def test_options_defaults_and_validation():
    o = md.PlayerOptions()
    assert o.compression == 0.0
    assert "compression=0.0" in repr(o)
    for bad in (1.5, -0.1, float("nan"), float("inf")):
        with pytest.raises(md.InvalidOptionError):
            md.Player.open_with("musics/i-wish-you-love.mp3", md.PlayerOptions(compression=bad))


def test_set_compression_ramps_and_reports(player):
    player.play()
    player.set_compression(0.7)
    settle()
    s = player.status()
    assert s.compression_target == pytest.approx(0.7)
    assert s.compression == pytest.approx(0.7)
    assert s.compression_reduction_db >= 0.0
    assert s.limiter_reduction_db >= 0.0
    player.set_compression(0)  # int aceito
    settle()
    s = player.status()
    assert s.compression == 0.0
    assert s.compression_reduction_db == 0.0


def test_out_of_range_is_clamped_and_counted(player):
    player.play()
    for _ in range(10):
        player.set_compression(5.0)
    player.set_compression(float("nan"))
    settle()
    s = player.status()
    assert s.compression_target == 1.0
    assert s.compression_clamps == 11
    player.set_compression(-3)
    assert player.status().compression_target == 0.0


def test_initial_compression_from_options():
    from conftest import open_or_skip

    p = open_or_skip(compression=0.4)
    try:
        s = p.status()
        assert s.compression_target == pytest.approx(0.4)
        assert s.compression == pytest.approx(0.4)  # já antes do primeiro callback
    finally:
        p.stop()


def test_limiter_reports_loud_volume():
    from conftest import open_or_skip

    p = open_or_skip(max_volume=4.0)
    try:
        p.play()
        p.set_volume(4.0)
        worst = 0.0
        for _ in range(20):
            settle(0.1)
            worst = max(worst, p.status().limiter_reduction_db)
        assert worst > 0.0  # volume 4 numa música normal: o limitador age
    finally:
        p.stop()


def test_wrong_type_is_type_error(player):
    with pytest.raises(TypeError):
        player.set_compression("muito")
