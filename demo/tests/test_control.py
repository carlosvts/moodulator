"""Testes da lógica pura da demo (sem câmera, sem áudio)."""

import math
import random
import sys
from collections import namedtuple
from pathlib import Path

import pytest

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))

from control import (  # noqa: E402
    SPEED_MAX,
    SPEED_MIN,
    HandSpeedController,
    OneEuroFilter,
    height_to_speed,
    palm_height,
)

P = namedtuple("P", "x y")
FPS = 30.0
DT = 1.0 / FPS
# Velocidade muda no máximo 2^(2 * MAX_RATE * DT) por quadro (~15 % a 30 Hz).
MAX_STEP_RATIO = 2 ** (2 * HandSpeedController.MAX_RATE * DT) + 1e-9


def hand_at(y: float, size: float = 0.1):
    """21 landmarks com a palma centrada em y; size = tamanho aparente da mão."""
    pts = [P(0.5, y)] * 21  # pontos irrelevantes
    pts[0] = P(0.5, y + size)  # pulso
    pts[5] = P(0.5 - size / 2, y - size / 3)
    pts[9] = P(0.5, y - size / 3)
    pts[17] = P(0.5 + size / 2, y - size / 3)
    return pts


# --- US1: mapeamento (SAFE-001) ---------------------------------------------


def test_height_to_speed_points():
    assert height_to_speed(0.0) == pytest.approx(0.5)
    assert height_to_speed(0.5) == pytest.approx(1.0)
    assert height_to_speed(1.0) == pytest.approx(2.0)


def test_height_to_speed_monotonic():
    hs = [i / 100 for i in range(101)]
    speeds = [height_to_speed(h) for h in hs]
    assert speeds == sorted(speeds)


@pytest.mark.parametrize("h", [-1.0, 2.0, -1e9, 1e9, math.inf, -math.inf, math.nan])
def test_height_to_speed_always_in_range(h):
    assert SPEED_MIN <= height_to_speed(h) <= SPEED_MAX


# --- US1: altura da palma (SIG-001) ------------------------------------------


def test_palm_height_top_middle_bottom():
    assert palm_height(hand_at(0.05)) == pytest.approx(1.0)
    assert palm_height(hand_at(0.5)) == pytest.approx(0.5)
    assert palm_height(hand_at(0.95)) == pytest.approx(0.0)


def test_palm_height_ignores_hand_size():
    # Mão perto (grande) ou longe (pequena) na mesma altura -> mesmo h.
    assert palm_height(hand_at(0.4, size=0.3)) == pytest.approx(
        palm_height(hand_at(0.4, size=0.05))
    )


# --- US1: suavização (SC-002, TIM-002, SAFE-002) ------------------------------


def test_still_hand_no_jitter():
    # Tremor de ±0,01 na altura (bem acima do típico do MediaPipe parado).
    rng = random.Random(0)
    ctl = HandSpeedController()
    speeds = []
    for i in range(int(5 * FPS)):
        speeds.append(ctl.update(i * DT, 0.5 + rng.uniform(-0.01, 0.01)))
    settled = speeds[int(FPS) :]  # depois de 1 s
    assert max(settled) - 1.0 <= 0.02
    assert 1.0 - min(settled) <= 0.02


def test_step_follows_quickly():
    ctl = HandSpeedController()
    t = 0.0
    for _ in range(int(2 * FPS)):
        ctl.update(t, 0.2)
        t += DT
    start = ctl.height
    reached = None
    for i in range(int(2 * FPS)):
        ctl.update(t, 0.8)
        t += DT
        if ctl.height >= start + 0.9 * (0.8 - start):
            reached = (i + 1) * DT
            break
    assert reached is not None and reached <= 0.3


def test_jump_is_not_instant():
    ctl = HandSpeedController()
    t = 0.0
    for _ in range(int(FPS)):
        ctl.update(t, 0.0)
        t += DT
    before = ctl.update(t, 0.0)
    after = ctl.update(t + DT, 1.0)
    assert before == pytest.approx(SPEED_MIN, abs=0.01)
    assert after / before <= MAX_STEP_RATIO  # não salta de 0,5 a 2,0 num quadro


def test_first_detection_does_not_jump():
    ctl = HandSpeedController()
    ctl.update(0.0, None)
    s = ctl.update(DT, 1.0)
    assert s < 1.5


# --- US2: mão perdida (FAIL-001, SC-004) -------------------------------------


def _raise_hand(ctl, until=2.0):
    t = 0.0
    while t < until:
        ctl.update(t, 1.0)
        t += DT
    return t


def test_lost_hand_holds_then_returns():
    ctl = HandSpeedController()
    t0 = _raise_hand(ctl)
    top = ctl.update(t0, 1.0)
    samples = {}
    t = t0
    while t < t0 + 4.0:
        t += DT
        samples[round(t - t0, 3)] = ctl.update(t, None)
    held = [s for dt, s in samples.items() if dt <= 0.45]
    assert all(s == pytest.approx(top) for s in held)
    falling = [s for dt, s in samples.items() if 0.6 <= dt <= 1.0]
    assert falling and max(falling) < top
    done = [s for dt, s in samples.items() if dt >= 2.5]
    assert all(s == pytest.approx(1.0) for s in done)


def test_short_dropout_does_not_move():
    ctl = HandSpeedController()
    t = _raise_hand(ctl)
    before = ctl.update(t, 1.0)
    for _ in range(2):
        t += DT
        assert ctl.update(t, None) == pytest.approx(before, abs=0.02)
    t += DT
    assert ctl.update(t, 1.0) == pytest.approx(before, abs=0.02)


def test_reacquire_while_returning_no_jump():
    ctl = HandSpeedController()
    t = _raise_hand(ctl)
    prev = ctl.update(t, 1.0)
    for _ in range(int(1.2 * FPS)):  # já voltando
        t += DT
        prev = ctl.update(t, None)
    for _ in range(int(FPS)):  # mão volta lá embaixo
        t += DT
        s = ctl.update(t, 0.0)
        assert MAX_STEP_RATIO ** -1 <= s / prev <= MAX_STEP_RATIO  # passo pequeno
        prev = s


def test_nan_reading_counts_as_no_hand():
    ctl = HandSpeedController()
    t = _raise_hand(ctl)
    ctl.update(t, math.nan)
    assert not ctl.hand_visible


# --- US4: determinismo (SC-007) ----------------------------------------------


def test_same_input_same_output():
    rng = random.Random(42)
    seq = []
    for i in range(600):
        h = None if rng.random() < 0.1 else rng.random()
        seq.append((i * DT, h))
    c1, c2 = HandSpeedController(), HandSpeedController()
    out1 = [c1.update(t, h) for t, h in seq]
    out2 = [c2.update(t, h) for t, h in seq]
    assert out1 == out2


def test_filter_dt_zero_returns_last():
    f = OneEuroFilter()
    f(0.0, 0.3)
    assert f(0.0, 0.9) == pytest.approx(0.3)
