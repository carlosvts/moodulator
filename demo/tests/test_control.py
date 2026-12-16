"""Testes da lógica pura da demo (sem câmera, sem áudio): altura da mão ->
parâmetro escolhido no teclado (D-51)."""

import math
import random
import sys
from collections import namedtuple
from pathlib import Path

import pytest

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))

import control  # noqa: E402
from control import (  # noqa: E402
    MOOD_NEUTRAL,
    MOOD_STATES,
    PARAM_KEYS,
    PARAMS,
    RESET_KEY,
    HandParams,
    SmoothedAxis,
    height_to_pitch,
    height_to_speed,
    height_to_tone,
    palm_height,
)

P = namedtuple("P", "x y")
FPS = 30
DT = 1 / FPS
RETURN = SmoothedAxis.HOLD_S + SmoothedAxis.RETURN_S


def hand_at(y: float, size: float = 0.1):
    """21 landmarks com a palma centrada em y; size = tamanho aparente da mão."""
    pts = [P(0.5, y)] * 21
    pts[0] = P(0.5, y + size)  # pulso
    pts[5] = P(0.5 - size / 2, y - size / 3)
    pts[9] = P(0.5, y - size / 3)
    pts[17] = P(0.5 + size / 2, y - size / 3)
    return pts


def run(hp, t, seconds, h):
    """`seconds` a 30 quadros/s com a mão na altura h (ou None). Devolve (t, valores)."""
    vals = None
    for _ in range(round(seconds * FPS)):
        t += DT
        vals = hp.update(t, h)
    return t, vals


# --- altura da palma e mapeamentos ------------------------------------------------


def test_palm_height_top_middle_bottom():
    assert palm_height(hand_at(0.5)) == pytest.approx(0.5)
    assert palm_height(hand_at(0.1)) == 1.0
    assert palm_height(hand_at(0.9)) == 0.0


def test_palm_height_ignores_hand_size():
    assert palm_height(hand_at(0.4, 0.05)) == pytest.approx(palm_height(hand_at(0.4, 0.2)))


def test_speed_mapping():
    assert height_to_speed(0.0) == pytest.approx(0.5)
    assert height_to_speed(0.5) == pytest.approx(1.0)
    assert height_to_speed(1.0) == pytest.approx(2.0)


def test_pitch_mapping_and_dead_zone():
    assert height_to_pitch(0.0) == pytest.approx(0.5)
    assert height_to_pitch(1.0) == pytest.approx(2.0)
    assert height_to_pitch(0.52) == 1.0  # +0,48 st -> zona morta


def test_tone_mapping_and_dead_zone():
    assert height_to_tone(0.0) == -1.0
    assert height_to_tone(1.0) == 1.0
    assert height_to_tone(0.55) == 0.0


@pytest.mark.parametrize("name", list(PARAMS))
def test_mappings_round_trip(name):
    p = PARAMS[name]
    for h in (0.0, 0.2, 0.8, 1.0):
        assert p.to_height(p.from_height(h)) == pytest.approx(h, abs=1e-9)
    assert p.from_height(p.to_height(p.original)) == pytest.approx(p.original)


def test_keys():
    assert PARAM_KEYS == {"v": "speed", "p": "pitch", "t": "tone", "r": "reverb"}
    used = set(PARAM_KEYS) | {RESET_KEY, "c", " ", "q"} | set(control.MOOD_KEYS) | {
        control.MOOD_AUTO_KEY
    }
    assert len(used) == len(PARAM_KEYS) + 4 + len(control.MOOD_KEYS) + 1  # sem tecla repetida


# --- HandParams ---------------------------------------------------------------------


def test_starts_on_speed_with_everything_original():
    hp = HandParams()
    assert hp.selected == "speed"
    assert hp.values == {"speed": 1.0, "pitch": 1.0, "tone": 0.0, "reverb": 0.0}


def test_hand_moves_only_the_selected_parameter():
    hp = HandParams()
    t, vals = run(hp, 0.0, 2.0, 1.0)  # mão no alto: velocidade 2x
    assert vals["speed"] == pytest.approx(2.0, rel=1e-3)
    assert vals["pitch"] == 1.0 and vals["tone"] == 0.0 and vals["reverb"] == 0.0


def test_switching_keeps_previous_value_and_effects_stack():
    hp = HandParams()
    t, _ = run(hp, 0.0, 2.0, 0.8)
    speed = hp.values["speed"]
    hp.select("pitch")
    t, vals = run(hp, t, 2.0, 1.0)
    assert vals["speed"] == pytest.approx(speed)  # congelou
    assert vals["pitch"] == pytest.approx(2.0, rel=1e-3)
    hp.select("reverb")
    t, vals = run(hp, t, 2.0, 0.6)
    assert vals["speed"] == pytest.approx(speed)
    assert vals["pitch"] == pytest.approx(2.0, rel=1e-3)
    assert vals["reverb"] == pytest.approx(0.6, abs=0.01)


def test_switch_starts_from_current_value_without_jump():
    hp = HandParams()
    t, _ = run(hp, 0.0, 2.0, 1.0)
    hp.select("pitch")  # mão continua no alto; o tom anda até +12 st, sem saltar
    prev = hp.values["pitch"]
    max_step = SmoothedAxis.MAX_RATE * DT * 2 * PARAMS["pitch"].from_height(1.0) + 1e-9
    for _ in range(FPS):
        t += DT
        cur = hp.update(t, 1.0)["pitch"]
        assert abs(cur - prev) <= max_step
        prev = cur
    assert prev == pytest.approx(2.0, rel=1e-3)


def test_reselecting_a_frozen_parameter_resumes_from_its_value():
    hp = HandParams()
    t, _ = run(hp, 0.0, 2.0, 0.25)  # velocidade ~0,71x
    slow = hp.values["speed"]
    hp.select("tone")
    hp.select("speed")
    t, vals = run(hp, t, DT, 0.25)  # mão no mesmo lugar: nada muda
    assert vals["speed"] == pytest.approx(slow, rel=1e-3)


def test_no_hand_returns_only_selected_to_original():
    hp = HandParams()
    t, _ = run(hp, 0.0, 2.0, 1.0)
    hp.select("reverb")
    t, _ = run(hp, t, 2.0, 0.9)
    t, vals = run(hp, t, 0.4, None)  # segura 0,5 s
    assert vals["reverb"] == pytest.approx(0.9, abs=0.01)
    t, vals = run(hp, t, RETURN, None)
    assert vals["reverb"] == pytest.approx(0.0, abs=1e-9)  # escolhido voltou
    assert vals["speed"] == pytest.approx(2.0, rel=1e-3)  # o outro ficou


def test_reset_key_returns_everything():
    hp = HandParams()
    t, _ = run(hp, 0.0, 2.0, 1.0)
    hp.select("tone")
    t, _ = run(hp, t, 2.0, 0.0)
    hp.reset()
    assert hp.values == {name: p.original for name, p in PARAMS.items()}
    assert hp.selected == "tone"
    t, vals = run(hp, t, DT, None)
    assert vals["tone"] == 0.0


def test_still_hand_does_not_jitter():
    rng = random.Random(5)
    hp = HandParams()
    speeds = []
    t = 0.0
    for _ in range(5 * FPS):
        t += DT
        speeds.append(hp.update(t, 0.5 + rng.uniform(-0.02, 0.02))["speed"])
    settled = speeds[FPS:]
    assert max(settled) / min(settled) < 1.05


def test_unknown_parameter():
    with pytest.raises(ValueError):
        HandParams().select("volume")


def test_nan_height_counts_as_no_hand():
    hp = HandParams()
    t, _ = run(hp, 0.0, 1.0, 1.0)
    t, vals = run(hp, t, RETURN + 0.2, math.nan)
    assert vals["speed"] == pytest.approx(1.0)


# --- humores e compressão --------------------------------------------------------------


def test_moods_with_hand_adjustments():
    from moodulator.mood import MoodMachine, MoodState

    class Status:
        max_volume = 0.8
        speed_target = 1.0
        volume_target = 1.0
        tone_target = 0.0
        resonance = 1.0
        pitch_target = 1.0
        reverb_target = 0.0
        compression_target = 0.0

    class Player:
        def __init__(self):
            self.sent = {}

        def status(self):
            return Status()

        def __getattr__(self, name):
            return lambda v: self.sent.__setitem__(name[4:], v)

    player = Player()
    t = [0.0]
    states = [MoodState(n, **v) for n, v in MOOD_STATES.items()]
    mood = MoodMachine(player, states, MOOD_NEUTRAL, clock=lambda: t[0])
    vals = {"speed": 1.5, "pitch": 1.0, "tone": 0.0, "reverb": 0.2}
    for p, v in vals.items():
        mood.adjust(p, v)
    t[0] += DT
    mood.update()
    assert player.sent["speed"] == pytest.approx(1.5)  # neutro: só a mão
    mood.go("calmo")
    for _ in range(3 * FPS):
        t[0] += DT
        mood.update()
    assert player.sent["speed"] == pytest.approx(0.85 * 1.5)  # humor x mão
    assert player.sent["reverb"] == pytest.approx(0.5 + 0.2)


def test_toggle_compression():
    assert control.toggle_compression(0.0) == control.COMPRESSION_ON
    assert control.toggle_compression(control.COMPRESSION_ON) == 0.0
