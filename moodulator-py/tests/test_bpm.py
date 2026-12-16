"""Detecção automática de BPM (spec 012): origem, confiança, set_bpm e limites.

Os áudios são gerados aqui (WAV de cliques e de silêncio); testes que abrem o
Player pulam sem dispositivo de áudio.
"""

import math
import random
import struct
import time
import wave

import pytest

import moodulator as md

FS = 44_100


def write_wav(path, samples):
    with wave.open(str(path), "wb") as w:
        w.setnchannels(1)
        w.setsampwidth(2)
        w.setframerate(FS)
        w.writeframes(b"".join(struct.pack("<h", int(max(-1, min(1, x)) * 32767)) for x in samples))
    return str(path)


def clicks(bpm, seconds):
    rng = random.Random(7)
    out = [0.0] * int(seconds * FS)
    burst = int(0.010 * FS)
    t = 0.0
    while int(t * FS) < len(out):
        s = round(t * FS)
        for j in range(min(burst, len(out) - s)):
            out[s + j] += 0.8 * math.exp(-j / (0.003 * FS)) * rng.uniform(-1, 1)
        t += 60.0 / bpm
    return out


def open_or_skip(path, **options):
    try:
        return md.Player.open_with(path, md.PlayerOptions(**options))
    except md.DeviceError as e:
        pytest.skip(f"sem dispositivo de áudio: {e}")


@pytest.fixture(scope="module")
def clicks_wav(tmp_path_factory):
    return write_wav(tmp_path_factory.mktemp("bpm") / "clicks120.wav", clicks(120.0, 20.0))


@pytest.fixture(scope="module")
def silence_wav(tmp_path_factory):
    return write_wav(tmp_path_factory.mktemp("bpm") / "silence.wav", [0.0] * (15 * FS))


def test_clicks_are_detected(clicks_wav):
    p = open_or_skip(clicks_wav)
    try:
        s = p.status()
        assert s.bpm_source == md.BpmSource.Detected
        assert s.bpm == pytest.approx(120.0, rel=0.02)
        assert 0.30 <= s.bpm_confidence <= 1.0
    finally:
        p.stop()


def test_set_bpm_with_detected_bpm(clicks_wav):
    p = open_or_skip(clicks_wav)
    try:
        t = time.perf_counter()
        p.set_bpm(60.0)
        assert time.perf_counter() - t <= 0.001  # TIM-002
        assert p.status().speed_target == pytest.approx(0.5, rel=0.02)
    finally:
        p.stop()


def test_set_bpm_is_limited_like_set_speed(clicks_wav):
    """SAFE-001: alvo absurdo -> velocidade limitada à faixa de set_speed, com rampa."""
    p = open_or_skip(clicks_wav)
    try:
        p.set_bpm(100_000.0)
        s = p.status()
        assert s.speed_target == pytest.approx(md.SPEED_MAX)
        assert s.speed_clamps >= 1
        p.set_bpm(1.0)
        assert p.status().speed_target == pytest.approx(md.SPEED_MIN)
    finally:
        p.stop()


def test_silence_is_unknown(silence_wav):
    p = open_or_skip(silence_wav)
    try:
        s = p.status()
        assert s.bpm_source == md.BpmSource.Unknown
        assert s.bpm is None
        assert s.bpm_confidence is not None and s.bpm_confidence < 0.30
        with pytest.raises(md.BpmUnknownError, match="not detected"):
            p.set_bpm(100.0)
    finally:
        p.stop()


def test_given_bpm_wins(silence_wav):
    p = open_or_skip(silence_wav, bpm=100.0)
    try:
        s = p.status()
        assert s.bpm_source == md.BpmSource.Given
        assert s.bpm == pytest.approx(100.0)
        assert s.bpm_confidence is None
    finally:
        p.stop()


def test_bpm_source_repr_and_eq():
    assert repr(md.BpmSource.Detected) == "BpmSource.Detected"
    assert md.BpmSource.Given != md.BpmSource.Unknown
