"""Teste de fumaça da wheel instalada (spec 011, contracts/workflows.md).

Roda num Python limpo, sem placa de som e sem a música de teste. Sai com
código != 0 se algo falhar. Uso: ``python ci/smoke.py``.
"""

import math
import struct
import sys
import tempfile
import wave
from pathlib import Path

import moodulator as md
from moodulator.mood import ChangeReason, MoodMachine, MoodState


# Faixas do contrato 010 (iguais a moodulator-py/tests/test_api.py).
RANGES = {
    "SPEED": (0.25, 4.0),
    "TONE": (-1.0, 1.0),
    "RESONANCE": (2**-0.5, 4.0),
    "PITCH": (0.5, 2.0),
    "REVERB": (0.0, 1.0),
    "COMPRESSION": (0.0, 1.0),
}


def ok(msg):
    print(f"ok  {msg}", flush=True)


def check_api():
    expected = {
        "Player", "PlayerOptions", "Status", "PlaybackState", "BpmSource", "MoodulatorError",
        "FileError", "FormatError", "DeviceError", "BpmUnknownError",
        "InvalidOptionError", "mood",
    }
    missing = expected - set(md.__all__)
    assert not missing, f"faltam em __all__: {sorted(missing)}"
    for name in md.__all__:
        assert hasattr(md, name), f"moodulator.{name} não existe"
    for p, (lo, hi) in RANGES.items():
        got = getattr(md, f"{p}_MIN"), getattr(md, f"{p}_MAX")
        assert abs(got[0] - lo) < 1e-6 and abs(got[1] - hi) < 1e-6, f"{p}: {got} != {(lo, hi)}"
    ok(f"import moodulator ({len(md.__all__)} nomes, faixas do contrato 010)")


class FakeClock:
    def __init__(self):
        self.t = 100.0

    def __call__(self):
        return self.t


class FakeStatus:
    """Os campos de Status que a máquina lê para o estado neutro."""

    max_volume = 1.0
    speed_target = 1.0
    volume_target = 0.8
    tone_target = 0.0
    resonance = 2**-0.5
    pitch_target = 1.0
    reverb_target = 0.0
    compression_target = 0.0


class FakePlayer:
    """Guarda os set_* recebidos; nenhum áudio."""

    def __init__(self):
        self.sent = {}

    def status(self):
        return FakeStatus()

    def __getattr__(self, name):
        if not name.startswith("set_"):
            raise AttributeError(name)
        return lambda v: self.sent.__setitem__(name[4:], v)


def check_mood():
    clock, player = FakeClock(), FakePlayer()
    states = [MoodState("calmo", speed=0.85, reverb=0.5), MoodState("agitado", speed=1.25)]
    m = MoodMachine(player, states, "neutro", clock=clock)
    change = None
    for _ in range(90):  # 3 s a 30 quadros/s com uma estimativa firme
        clock.t += 1 / 30
        m.observe("calmo", 0.9)
        change = m.update() or change
    assert change is not None and change.current == "calmo", change
    assert change.reason is ChangeReason.ESTIMATE, change
    forced = m.go("agitado")
    assert forced is not None and forced.reason is ChangeReason.FORCED, forced
    for _ in range(90):
        clock.t += 1 / 30
        m.update()
    assert abs(player.sent["speed"] - 1.25) < 1e-6, player.sent
    assert md.SPEED_MIN <= player.sent["speed"] <= md.SPEED_MAX
    ok("máquina de estados (estimativa → calmo, go → agitado)")


def tiny_wav(path):
    rate = 44100
    frames = b"".join(
        struct.pack("<hh", s, s)
        for s in (int(3000 * math.sin(2 * math.pi * 440 * i / rate)) for i in range(rate // 5))
    )
    with wave.open(str(path), "wb") as w:
        w.setnchannels(2)
        w.setsampwidth(2)
        w.setframerate(rate)
        w.writeframes(frames)


def check_player():
    try:
        md.Player.open("nao/existe.mp3")
    except md.FileError:
        ok("arquivo inexistente → FileError")
    else:
        raise AssertionError("abrir arquivo inexistente não deu FileError")

    with tempfile.TemporaryDirectory() as d:
        path = Path(d) / "tom.wav"
        tiny_wav(path)
        try:
            p = md.Player.open(str(path))
        except md.DeviceError as e:
            ok(f"sem placa de som → DeviceError ({e})")
        else:
            p.stop()
            ok("player abriu e parou")


def main():
    print(f"Python {sys.version.split()[0]}, moodulator em {Path(md.__file__).parent}")
    check_api()
    check_mood()
    check_player()
    print("smoke: tudo ok")


if __name__ == "__main__":
    main()
