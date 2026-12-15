"""US1 e US2: transporte, parâmetros e retrato pelo Python."""

import time

import pytest

import moodulator as md

STATUS_FIELDS = {
    "state": md.PlaybackState,
    "position": float,
    "duration": float,
    "speed_target": float,
    "speed": float,
    "volume_target": float,
    "volume": float,
    "max_volume": float,
    "bpm": (float, type(None)),
    "stream_errors": int,
    "buffer_frames": int,
    "latency_ms": (float, type(None)),
    "speed_clamps": int,
    "volume_clamps": int,
    "seek_clamps": int,
    "tone_target": float,
    "tone": float,
    "resonance": float,
    "tone_clamps": int,
    "resonance_clamps": int,
    "pitch_target": float,
    "pitch": float,
    "pitch_clamps": int,
    "reverb_target": float,
    "reverb": float,
    "reverb_clamps": int,
    "compression_target": float,
    "compression": float,
    "compression_clamps": int,
    "compression_reduction_db": float,
    "limiter_reduction_db": float,
}


def wait_state(player, state, timeout=1.0):
    end = time.monotonic() + timeout
    while time.monotonic() < end:
        if player.status().state == state:
            return True
        time.sleep(0.02)
    return False


def test_open_starts_paused_at_zero(player):
    s = player.status()
    assert s.state == md.PlaybackState.Paused
    assert s.position == 0.0
    assert s.duration > 0


def test_transport(player):
    player.play()
    assert wait_state(player, md.PlaybackState.Playing)
    player.pause()
    assert wait_state(player, md.PlaybackState.Paused)
    player.play()
    assert wait_state(player, md.PlaybackState.Playing)
    player.stop()
    assert wait_state(player, md.PlaybackState.Stopped)


def test_parameters_reach_core(player):
    player.set_speed(1.5)
    player.set_volume(0.5)
    player.set_looping(True)
    s = player.status()
    assert s.speed_target == pytest.approx(1.5)
    assert s.volume_target == pytest.approx(0.5)


def test_ints_accepted(player):
    player.set_speed(1)
    player.seek(30)
    player.set_volume(0)
    assert player.status().speed_target == pytest.approx(1.0)


def test_wrong_type_is_type_error(player):
    with pytest.raises(TypeError):
        player.set_speed("fast")
    with pytest.raises(TypeError):
        player.seek(None)


def test_status_fields_and_types(player):
    s = player.status()
    for name, typ in STATUS_FIELDS.items():
        assert isinstance(getattr(s, name), typ), name
    assert "PlaybackState.Paused" in repr(s)


def test_is_terminal(player):
    assert not md.PlaybackState.Playing.is_terminal()
    assert not md.PlaybackState.Paused.is_terminal()
    assert md.PlaybackState.Stopped.is_terminal()
    assert md.PlaybackState.Finished.is_terminal()
    assert md.PlaybackState.DeviceLost.is_terminal()
    player.stop()
    assert wait_state(player, md.PlaybackState.Stopped)
    assert player.status().state.is_terminal()


def test_options_defaults_and_repr():
    o = md.PlayerOptions()
    assert o.max_volume == 1.0
    assert o.bpm is None
    assert o.looping is False
    assert o.rewind_on_end is False
    o.bpm = 120
    assert "bpm=120.0" in repr(o)
    with pytest.raises(TypeError):
        md.PlayerOptions(1.0)  # só palavras-chave
