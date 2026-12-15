"""Testes da lógica pura da demo (sem câmera, sem áudio)."""

import math
import random
import sys
from collections import namedtuple
from pathlib import Path

import pytest

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))

import control  # noqa: E402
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


# --- 006: eixo horizontal -> timbre ------------------------------------------

from control import HandToneController, SmoothedAxis, palm_x, x_to_tone  # noqa: E402


def test_x_to_tone_points_and_range():
    assert x_to_tone(0.15) == pytest.approx(-1.0)
    assert x_to_tone(0.5) == pytest.approx(0.0)
    assert x_to_tone(0.85) == pytest.approx(1.0)
    assert x_to_tone(math.nan) == 0.0
    for x in (-3.0, 0.0, 1.0, 9.0):
        assert -1.0 <= x_to_tone(x) <= 1.0
    xs = [i / 100 for i in range(101)]
    tones = [x_to_tone(x) for x in xs]
    assert all(b >= a for a, b in zip(tones, tones[1:]))


def test_palm_x_mirrored():
    hand = [P(0.2, 0.5)] * 21
    assert palm_x(hand, mirrored=False) == pytest.approx(0.2)
    assert palm_x(hand, mirrored=True) == pytest.approx(0.8)


def test_tone_jitter_is_smoothed():
    rng = random.Random(6)
    ctl = HandToneController()
    tones = []
    for i in range(int(5 * FPS)):
        tones.append(ctl.update(i * DT, 0.5 + rng.uniform(-0.02, 0.02)))
    settled = tones[int(FPS):]
    assert max(abs(t) for t in settled) <= 0.05


def test_tone_returns_to_neutral_without_hand():
    ctl = HandToneController()
    t = 0.0
    for _ in range(int(2 * FPS)):  # mão bem à esquerda
        ctl.update(t, 0.1)
        t += DT
    left = ctl.update(t, 0.1)
    assert left == pytest.approx(-1.0)
    lost_at = t
    while t < lost_at + 0.5 - DT:  # segura 0,5 s
        t += DT
        assert ctl.update(t, None) == pytest.approx(-1.0)
    while t < lost_at + 2.6:  # volta em 2 s
        t += DT
        ctl.update(t, None)
    assert ctl.update(t, None) == pytest.approx(0.0, abs=1e-9)


def test_tone_reacquire_has_no_jump():
    ctl = HandToneController()
    t = 0.0
    for _ in range(int(3 * FPS)):  # sem mão: neutro
        ctl.update(t, None)
        t += DT
    prev = ctl.update(t, None)
    # Mão aparece na direita: o timbre anda no máximo MAX_RATE * DT * 2 por quadro.
    max_step = 2 * SmoothedAxis.MAX_RATE * DT / 0.70 + 1e-9
    for _ in range(int(FPS)):
        t += DT
        cur = ctl.update(t, 0.95)
        assert abs(cur - prev) <= max_step
        prev = cur


# --- Tom pela pinça (spec 007) ------------------------------------------------


def _hand(scale, pinch_ratio, cx=0.5, cy=0.5):
    """Mão sintética: palma (0 -> 9) de tamanho `scale`; pontas 4 e 8 afastadas
    `pinch_ratio * scale`. Os outros pontos ficam no centro."""
    from types import SimpleNamespace as P

    pts = [P(x=cx, y=cy) for _ in range(21)]
    pts[0] = P(x=cx, y=cy + scale / 2)
    pts[9] = P(x=cx, y=cy - scale / 2)
    pts[4] = P(x=cx - pinch_ratio * scale / 2, y=cy)
    pts[8] = P(x=cx + pinch_ratio * scale / 2, y=cy)
    return pts


def test_pinch_openness_ignores_distance_to_camera():
    near = control.pinch_openness(_hand(0.4, 0.6))
    far = control.pinch_openness(_hand(0.1, 0.6, cx=0.2))
    assert near == pytest.approx(0.6)
    assert far == pytest.approx(0.6)
    # Landmarks degenerados (palma de tamanho 0) não explodem.
    assert control.pinch_openness(_hand(0.0, 0.5)) == 0.0


def test_axis_to_pitch_mapping():
    a2p = control.axis_to_pitch
    assert a2p(0.0) == pytest.approx(0.5)
    assert a2p(0.5) == 1.0
    assert a2p(1.0) == pytest.approx(2.0)
    assert a2p(-3.0) == pytest.approx(0.5) and a2p(9.0) == pytest.approx(2.0)
    assert a2p(float("nan")) == 1.0
    # Zona morta: menos de 1 semitom vira o original.
    assert a2p(0.5 + 0.9 / 24) == 1.0
    assert a2p(0.5 + 1.1 / 24) > 1.0
    # Monotônico.
    vals = [a2p(i / 100) for i in range(101)]
    assert all(b >= a for a, b in zip(vals, vals[1:]))
    # Neutro do eixo corresponde a uma abertura dentro da faixa.
    assert control.openness_to_axis(0.6) == pytest.approx(0.5)
    assert control.openness_to_axis(float("nan")) == 0.5


def test_pinch_jitter_does_not_detune():
    ctl = control.HandPitchController()
    rng = random.Random(7)
    pitches = []
    for i in range(300):
        v = 0.5 + rng.uniform(-0.02, 0.02)  # pinça parada com tremor
        pitches.append(ctl.update(i / 30, v))
    assert all(p == 1.0 for p in pitches[30:])


def test_no_hand_returns_pitch_to_original():
    ctl = control.HandPitchController()
    t = 0.0
    for _ in range(60):
        ctl.update(t, 1.0)
        t += 1 / 30
    assert ctl.update(t, 1.0) == pytest.approx(2.0, abs=0.05)
    lost = t
    while t < lost + control.SmoothedAxis.HOLD_S + control.SmoothedAxis.RETURN_S + 0.1:
        t += 1 / 30
        p = ctl.update(t, None)
    assert p == 1.0


def test_pinch_rate_is_limited():
    ctl = control.HandPitchController()
    ctl.update(0.0, 0.5)
    ctl.update(1 / 30, 1.0)  # pinça abre de uma vez
    assert ctl.axis <= 0.5 + control.SmoothedAxis.MAX_RATE / 30 + 1e-9


# --- Reverb pela segunda mão (spec 008) ----------------------------------------


def test_roles_one_then_two_hands():
    r = control.HandRoles()
    assert r.update([(0.3, 0.5)]) == (0, None)  # uma mão: principal
    assert r.update([(0.7, 0.4), (0.31, 0.5)]) == (1, 0)  # ordem trocada: segue a posição
    assert r.update([(0.32, 0.5), (0.69, 0.4)]) == (0, 1)


def test_roles_crossing_in_small_steps_keeps_roles():
    r = control.HandRoles()
    a, b = 0.2, 0.8
    r.update([(a, 0.5), (b, 0.5)])
    # Mãos se aproximam e se cruzam em passos pequenos, em alturas diferentes.
    for k in range(40):
        a += 0.015
        b -= 0.015
        main_i, second_i = r.update([(b, 0.3), (a, 0.6)])
        assert (main_i, second_i) == (1, 0)


def test_roles_no_promotion_and_third_hand_ignored():
    r = control.HandRoles()
    r.update([(0.3, 0.5), (0.7, 0.5)])
    # A principal some: a que ficou continua segunda.
    assert r.update([(0.7, 0.5)]) == (None, 0)
    # Uma mão nova aparece: vira principal; a segunda segue a mesma.
    assert r.update([(0.71, 0.5), (0.2, 0.5)]) == (1, 0)
    # Terceira mão com os dois papéis ocupados: ignorada.
    assert r.update([(0.72, 0.5), (0.21, 0.5), (0.5, 0.1)]) == (1, 0)
    # Nenhuma mão: tudo some.
    assert r.update([]) == (None, None)
    assert r.update([(0.5, 0.5)]) == (0, None)


def test_height_to_reverb():
    assert control.height_to_reverb(0.0) == 0.0
    assert control.height_to_reverb(1.0) == 1.0
    assert control.height_to_reverb(1.7) == 1.0
    assert control.height_to_reverb(float("nan")) == 0.0


def test_reverb_returns_to_zero_without_second_hand():
    ctl = control.HandReverbController()
    t = 0.0
    for _ in range(60):
        ctl.update(t, 1.0)
        t += 1 / 30
    assert ctl.update(t, 1.0) == pytest.approx(1.0, abs=0.05)
    lost = t
    while t < lost + control.SmoothedAxis.HOLD_S + control.SmoothedAxis.RETURN_S + 0.1:
        t += 1 / 30
        r = ctl.update(t, None)
    assert r == 0.0


def test_reverb_jitter_is_small():
    ctl = control.HandReverbController()
    rng = random.Random(3)
    t = 0.0
    for _ in range(60):
        ctl.update(t, 0.5)
        t += 1 / 30
    vals = []
    for _ in range(300):
        vals.append(ctl.update(t, 0.5 + rng.uniform(-0.02, 0.02)))
        t += 1 / 30
    # Mesmo critério do timbre (±0,05 em -1..1 = ±0,025 em 0..1).
    assert max(abs(v - 0.5) for v in vals) <= 0.025


# --- Compressão por tecla (spec 009) -------------------------------------------


def test_toggle_compression():
    assert control.toggle_compression(0.0) == control.COMPRESSION_ON == 0.7
    assert control.toggle_compression(0.7) == 0.0
    assert control.toggle_compression(0.3) == 0.0  # qualquer valor ligado desliga
    on = control.toggle_compression(0.0)
    assert control.toggle_compression(on) == 0.0


# --- Humores por tecla (spec 010) ---------------------------------------------


def test_mood_states_are_valid_and_neutral_keeps_todays_sound():
    from moodulator.mood import MoodMachine, MoodState

    states = [MoodState(name, **values) for name, values in control.MOOD_STATES.items()]
    assert set(control.MOOD_KEYS.values()) == set(control.MOOD_STATES)
    assert control.MOOD_AUTO_KEY not in control.MOOD_KEYS

    class Status:  # player recém-aberto pela demo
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
    mood = MoodMachine(player, states, control.MOOD_NEUTRAL, clock=lambda: t[0])
    # No neutro, gestos -> exatamente os valores que a demo mandava antes do 010.
    for speed, tone, pitch, reverb, comp in [(1.4, -0.5, 0.8, 0.3, 0.7), (0.6, 0.9, 1.5, 0.0, 0.0)]:
        t[0] += 1 / 30
        for p, v in (("speed", speed), ("tone", tone), ("pitch", pitch), ("reverb", reverb),
                     ("compression", comp)):
            mood.adjust(p, v)
        mood.update()
        assert player.sent == pytest.approx(
            {"speed": speed, "tone": tone, "pitch": pitch, "reverb": reverb, "compression": comp}
        )
