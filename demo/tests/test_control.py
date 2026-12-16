"""Testes da lógica pura da demo (sem câmera, sem áudio): poses -> humores (D-50)."""

import math
import sys
from collections import namedtuple
from pathlib import Path

import pytest

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))

import control  # noqa: E402
from control import (  # noqa: E402
    MOOD_NEUTRAL,
    MOOD_STATES,
    POSE_MOODS,
    palm_center,
    pose_estimate,
    pose_legend,
)

from moodulator.mood import ChangeReason, MoodMachine, MoodState  # noqa: E402

P = namedtuple("P", "x y")
FPS = 30
DT = 1 / FPS


# --- palma (marcador na janela) -------------------------------------------------


def test_palm_center():
    pts = [P(0.0, 0.0)] * 21
    pts[0], pts[5], pts[9], pts[17] = P(0.4, 0.6), P(0.3, 0.4), P(0.4, 0.4), P(0.5, 0.4)
    assert palm_center(pts) == pytest.approx((0.4, 0.45))


# --- pose -> estimativa -----------------------------------------------------------


def test_pose_map_covers_every_mood_once():
    assert set(POSE_MOODS.values()) == set(MOOD_STATES) | {MOOD_NEUTRAL}
    assert len(set(POSE_MOODS.values())) == len(POSE_MOODS)


@pytest.mark.parametrize(
    "gesture, mood", [("Thumb_Up", "alegre"), ("Victory", "agitado"),
                      ("Closed_Fist", "calmo"), ("Open_Palm", MOOD_NEUTRAL)]
)
def test_pose_estimate_known(gesture, mood):
    assert pose_estimate(gesture, 0.8) == (mood, pytest.approx(0.8))


@pytest.mark.parametrize(
    "gesture, score",
    [(None, 0.9), ("Thumb_Up", None), ("None", 0.9), ("Pointing_Up", 0.9),
     ("Thumb_Down", 0.9), ("ILoveYou", 0.9), ("Thumb_Up", math.nan), ("Thumb_Up", math.inf)],
)
def test_pose_estimate_ignored(gesture, score):
    assert pose_estimate(gesture, score) is None


def test_pose_estimate_clamps_confidence():
    assert pose_estimate("Victory", 1.7)[1] == 1.0
    assert pose_estimate("Victory", -0.2)[1] == 0.0


def test_pose_legend_lists_all_poses():
    text = pose_legend()
    for mood in POSE_MOODS.values():
        assert mood in text


# --- poses na máquina de humor (com relógio e player falsos) -------------------------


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
        if not name.startswith("set_"):
            raise AttributeError(name)
        return lambda v: self.sent.__setitem__(name[4:], v)


def machine():
    t = [100.0]
    states = [MoodState(name, **values) for name, values in MOOD_STATES.items()]
    m = MoodMachine(Player(), states, MOOD_NEUTRAL, clock=lambda: t[0])
    return m, t


def run(m, t, seconds, gesture, score=0.85):
    """`seconds` a 30 quadros/s com a mesma pose; devolve as trocas."""
    changes = []
    for _ in range(round(seconds * FPS)):
        t[0] += DT
        est = pose_estimate(gesture, score)
        if est is not None:
            m.observe(*est)
        if (c := m.update()) is not None:
            changes.append(c)
    return changes


def test_held_pose_switches_mood_after_confirmation():
    m, t = machine()
    assert run(m, t, 0.8, "Thumb_Up") == []  # ainda confirmando (1 s)
    changes = run(m, t, 0.5, "Thumb_Up")
    assert [(c.current, c.reason) for c in changes] == [("alegre", ChangeReason.ESTIMATE)]


def test_flicker_between_poses_does_not_switch():
    m, t = machine()
    changes = []
    for i in range(3 * FPS):  # pose trocando a cada 2 quadros (detector instável)
        changes += run(m, t, 2 * DT, "Thumb_Up" if (i // 2) % 2 == 0 else "Victory", 0.65)
    # as duas estimativas ficam válidas e empatam; nenhuma vence a outra por 1 s
    assert all(c.reason is ChangeReason.ESTIMATE for c in changes)
    assert len(changes) <= 1


def test_low_confidence_pose_is_ignored():
    m, t = machine()
    assert run(m, t, 3.0, "Closed_Fist", score=0.45) == []
    assert m.state == MOOD_NEUTRAL


def test_open_palm_and_no_hand_return_to_neutral():
    m, t = machine()
    run(m, t, 1.5, "Victory")
    assert m.state == "agitado"
    # palma aberta: neutro explícito, depois do tempo mínimo no humor (3 s)
    changes = run(m, t, 6.0, "Open_Palm")
    assert m.state == MOOD_NEUTRAL and changes
    # trocar de pose leva ~3 s: a estimativa anterior ainda vale por 2 s
    # (no_estimates) e segura o humor atual; depois, 1 s de confirmação
    run(m, t, 2.5, "Closed_Fist")
    assert m.state == MOOD_NEUTRAL
    run(m, t, 1.0, "Closed_Fist")
    assert m.state == "calmo"
    # sem mão: volta ao neutro sozinho
    changes = run(m, t, 6.0, None)
    assert m.state == MOOD_NEUTRAL
    assert changes[-1].reason in (ChangeReason.NO_ESTIMATES, ChangeReason.BELOW_EXIT)


def test_neutral_sends_opening_sound():
    m, t = machine()
    player = m._player
    m.adjust("compression", 0.0)
    t[0] += DT
    m.update()
    assert player.sent.get("speed", 1.0) == pytest.approx(1.0)
    assert player.sent.get("tone", 0.0) == pytest.approx(0.0)


# --- Compressão por tecla (spec 009) -------------------------------------------


def test_toggle_compression():
    assert control.toggle_compression(0.0) == control.COMPRESSION_ON
    assert control.toggle_compression(control.COMPRESSION_ON) == 0.0
    assert control.toggle_compression(0.3) == 0.0


def test_mood_keys_are_consistent():
    assert set(control.MOOD_KEYS.values()) == set(MOOD_STATES)
    assert control.MOOD_AUTO_KEY not in control.MOOD_KEYS
