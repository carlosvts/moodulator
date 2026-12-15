"""Máquina de estados de humor (spec 010): relógio e player falsos, sem áudio.

Um teste no fim usa o player de verdade (pula sem dispositivo).
"""

import math
import random
import time

import pytest

import moodulator as md
from moodulator.mood import (
    PARAMS,
    ChangeReason,
    MoodConfig,
    MoodMachine,
    MoodState,
)

FPS = 30
DT = 1 / FPS
RANGES = {
    "speed": (md.SPEED_MIN, md.SPEED_MAX),
    "tone": (md.TONE_MIN, md.TONE_MAX),
    "resonance": (md.RESONANCE_MIN, md.RESONANCE_MAX),
    "pitch": (md.PITCH_MIN, md.PITCH_MAX),
    "reverb": (md.REVERB_MIN, md.REVERB_MAX),
    "compression": (md.COMPRESSION_MIN, md.COMPRESSION_MAX),
}
LOG = {"speed", "pitch", "resonance"}


class FakeClock:
    def __init__(self, t=100.0):
        self.t = t

    def advance(self, dt):
        self.t += dt

    def __call__(self):
        return self.t


class FakeStatus:
    def __init__(self, max_volume):
        self.max_volume = max_volume
        self.speed_target = 1.0
        self.volume_target = 0.8
        self.tone_target = 0.0
        self.resonance = 2**-0.5
        self.pitch_target = 1.0
        self.reverb_target = 0.0
        self.compression_target = 0.0


class FakePlayer:
    """Grava os set_*; conta como clamp qualquer valor fora da faixa do player."""

    def __init__(self, max_volume=1.0, clock=None):
        self.max_volume = max_volume
        self.clock = clock
        self.calls = []
        self.clamps = 0
        self.current = {}

    def status(self):
        return FakeStatus(self.max_volume)

    def __getattr__(self, name):
        if not name.startswith("set_"):
            raise AttributeError(name)
        param = name[4:]

        def setter(v):
            lo, hi = RANGES.get(param, (0.0, self.max_volume))
            if not lo - 1e-6 <= v <= hi + 1e-6:
                self.clamps += 1
            self.calls.append((param, v, self.clock() if self.clock else None))
            self.current[param] = v

        return setter


STATES = [
    MoodState("calmo", speed=0.85, tone=-0.3, reverb=0.5),
    MoodState("alegre", speed=1.1, pitch=2 ** (2 / 12), tone=0.2),
    MoodState("agitado", speed=1.25, tone=0.4, compression=0.7),
]


def make(config=None, max_volume=1.0, states=STATES, neutral="neutro"):
    clock = FakeClock()
    player = FakePlayer(max_volume, clock)
    m = MoodMachine(player, states, neutral, config=config, clock=clock)
    return m, clock, player


def run(m, clock, seconds, estimates=None):
    """Roda `seconds` a 30 quadros/s; estimates(t) -> lista de (rótulo, conf). Devolve trocas."""
    changes = []
    start = clock.t
    for _ in range(round(seconds * FPS)):
        clock.advance(DT)
        for label, conf in estimates(clock.t - start) if estimates else []:
            m.observe(label, conf)
        if (c := m.update()) is not None:
            changes.append(c)
    return changes


# --- definição (FR-014, FAIL-004) ---------------------------------------------


@pytest.mark.parametrize(
    "kwargs",
    [
        dict(speed=5.0),
        dict(speed=0.1),
        dict(tone=float("nan")),
        dict(reverb=-0.1),
        dict(pitch=3.0),
        dict(compression=1.5),
        dict(resonance=0.5),
        dict(volume=-1.0),
        dict(speed="rápido"),
    ],
)
def test_state_out_of_range_is_value_error(kwargs):
    with pytest.raises(ValueError, match="x"):
        MoodState("x", **kwargs)


def test_invalid_definitions():
    with pytest.raises(ValueError):
        MoodState("")
    with pytest.raises(TypeError):
        MoodState("x", tempo=1.0)
    with pytest.raises(ValueError, match="repetidos"):
        make(states=[MoodState("a"), MoodState("a")])
    with pytest.raises(ValueError, match="neutro"):
        make(states=[MoodState("neutro")])
    with pytest.raises(ValueError, match="max_volume"):
        make(states=[MoodState("alto", volume=1.5)], max_volume=1.0)
    for cfg in (dict(exit=0.6), dict(enter=0.0), dict(confirm=-1), dict(no_estimates=0),
                dict(transition=float("inf"))):
        with pytest.raises(ValueError):
            MoodConfig(**cfg)
    m, _, _ = make()
    with pytest.raises(ValueError):
        m.go("inexistente")
    with pytest.raises(ValueError):
        m.adjust("bpm", 1.0)


def test_starts_neutral_and_sends_nothing_until_update():
    m, clock, player = make()
    assert m.state == "neutro"
    assert player.calls == []
    clock.advance(DT)
    assert m.update() is None
    # Só parâmetros que algum estado define, com os valores neutros do player.
    assert player.current == {"speed": 1.0, "tone": 0.0, "pitch": 1.0, "reverb": 0.0,
                              "compression": 0.0}
    n = len(player.calls)
    clock.advance(DT)
    m.update()
    assert len(player.calls) == n  # nada mudou, nada enviado


# --- US1: histerese (SC-001, SC-002) -------------------------------------------


def test_firm_estimate_switches_after_confirm():
    m, clock, _ = make()
    changes = run(m, clock, 3, lambda t: [("agitado", 0.8)])
    assert len(changes) == 1
    c = changes[0]
    assert (c.previous, c.current, c.reason) == ("neutro", "agitado", ChangeReason.ESTIMATE)
    first = 100.0 + DT  # primeira estimativa
    assert abs((c.time - first) - 1.0) <= DT + 1e-9


def test_noise_between_thresholds_never_switches():
    m, clock, _ = make()
    rng = random.Random(10)
    changes = run(m, clock, 60, lambda t: [("alegre", 0.5 + rng.uniform(-0.15, 0.15))])
    assert changes == []
    # E dentro de um estado, o mesmo ruído não o derruba.
    m.go("alegre")
    m.release()
    changes = run(m, clock, 60, lambda t: [("alegre", 0.5 + rng.uniform(-0.1, 0.1))])
    assert changes == []
    assert m.state == "alegre"


def test_below_exit_returns_to_neutral():
    m, clock, _ = make()
    run(m, clock, 5, lambda t: [("calmo", 0.9)])
    assert m.state == "calmo"
    assert run(m, clock, 5, lambda t: [("calmo", 0.5)]) == []
    changes = run(m, clock, 2, lambda t: [("calmo", 0.3)])
    assert [c.reason for c in changes] == [ChangeReason.BELOW_EXIT]
    assert abs(changes[0].time - (clock.t - 2 + DT) - 1.0) <= DT + 1e-9


def test_no_estimates_returns_to_neutral_in_two_seconds():
    m, clock, _ = make()
    run(m, clock, 5, lambda t: [("agitado", 0.9)])  # entrou em ~1 s; min_stay cumprido em 4 s
    last = clock.t
    changes = run(m, clock, 3)
    assert [c.reason for c in changes] == [ChangeReason.NO_ESTIMATES]
    assert abs((changes[0].time - last) - 2.0) <= DT + 1e-9


def test_min_stay_delays_no_estimates():
    m, clock, _ = make()
    changes = run(m, clock, 1.2, lambda t: [("agitado", 0.9)])
    entered = changes[0].time
    changes = run(m, clock, 4)
    assert abs(changes[0].time - entered - 3.0) <= DT + 1e-9  # min_stay vence os 2 s


def test_min_stay_blocks_estimate_switch():
    m, clock, _ = make()
    entered = run(m, clock, 1.2, lambda t: [("calmo", 0.9)])[0].time
    changes = run(m, clock, 5, lambda t: [("agitado", 0.95)])
    assert changes[0].current == "agitado"
    assert changes[0].time - entered >= 3.0 - 1e-9


def test_strongest_candidate_wins_and_ties_keep_candidate():
    m, clock, _ = make()
    changes = run(m, clock, 2, lambda t: [("calmo", 0.7), ("agitado", 0.9)])
    assert changes[0].current == "agitado"
    m2, clock2, _ = make()
    run(m2, clock2, 0.5, lambda t: [("alegre", 0.8)])
    changes = run(m2, clock2, 2, lambda t: [("alegre", 0.8), ("calmo", 0.8)])
    assert changes[0].current == "alegre"  # empate: mantém o candidato que já contava


def test_direct_switch_between_states():
    m, clock, _ = make()
    run(m, clock, 4, lambda t: [("calmo", 0.9)])
    changes = run(m, clock, 3, lambda t: [("calmo", 0.5), ("agitado", 0.8)])
    assert [(c.previous, c.current) for c in changes] == [("calmo", "agitado")]


def test_undefined_parameter_goes_neutral_and_untouched_params_never_sent():
    m, clock, player = make()
    run(m, clock, 5, lambda t: [("calmo", 0.9)])
    assert player.current["reverb"] == pytest.approx(0.5)
    run(m, clock, 8, lambda t: [("agitado", 0.9)])
    assert player.current["reverb"] == pytest.approx(0.0)  # agitado não define reverb
    assert {p for p, _, _ in player.calls} == {"speed", "tone", "pitch", "reverb", "compression"}


def test_invalid_estimates_are_counted_and_warned_once(capsys):
    m, clock, _ = make()
    for _ in range(3):
        m.observe("triste", 0.9)
        m.observe("calmo", float("nan"))
    m.observe("calmo", 7.0)  # limitada a 1
    with pytest.raises(TypeError):
        m.observe("calmo", "alto")
    s = m.status()
    assert (s.unknown_labels, s.invalid_estimates) == (3, 3)
    assert s.confidences == {"calmo": 1.0}
    err = capsys.readouterr().err
    assert err.count("MOODULATOR[WARN]") == 2


def test_time_not_advancing_does_nothing():
    m, clock, player = make()
    clock.advance(DT)
    m.update()
    n = len(player.calls)
    clock.advance(-1.0)
    m.observe("agitado", 1.0)
    assert m.update() is None
    assert len(player.calls) == n


# --- US2: transições (SC-003, SC-004) ------------------------------------------


def _scale(p, v):
    return math.log(v) if p in LOG else v


def _max_steps(player, start=0):
    """Maior passo por parâmetro entre envios consecutivos (na escala de interpolação)."""
    last, worst = {}, {}
    for p, v, _ in player.calls[start:]:
        if p in last:
            worst[p] = max(worst.get(p, 0.0), abs(_scale(p, v) - _scale(p, last[p])))
        last[p] = v
    return worst


def test_transition_steps_are_bounded_and_end_on_time():
    m, clock, player = make()
    run(m, clock, 0.5)
    n = len(player.calls)
    m.go("agitado")
    t_go = clock.t
    run(m, clock, 3)
    worst = _max_steps(player, n)
    for p, (a, b) in {"speed": (1.0, 1.25), "tone": (0.0, 0.4), "compression": (0.0, 0.7)}.items():
        linear_step = abs(_scale(p, b) - _scale(p, a)) / (2.0 * FPS)
        assert worst[p] <= 1.5 * linear_step + 1e-9, p
    last_speed = max(t for p, _, t in player.calls if p == "speed")
    assert abs(last_speed - t_go - 2.0) <= DT + 1e-9
    assert player.current["speed"] == pytest.approx(1.25)
    assert m.status().transition == 1.0


def test_switch_mid_transition_starts_from_current_values():
    m, clock, player = make()
    clock.advance(DT)
    m.update()
    m.go("agitado")
    run(m, clock, 1.0)
    mid = player.current["speed"]
    assert 1.0 < mid < 1.25
    n = len(player.calls)
    m.go("calmo")
    run(m, clock, 2.5)
    first_after = next(v for p, v, _ in player.calls[n:] if p == "speed")
    linear_step = abs(math.log(0.85) - math.log(mid)) / (2.0 * FPS)
    assert abs(math.log(first_after) - math.log(mid)) <= 1.5 * linear_step + 1e-9
    assert player.current["speed"] == pytest.approx(0.85)


def test_same_script_same_result():
    def once():
        m, clock, player = make()
        rng = random.Random(3)
        changes = run(
            m, clock, 30,
            lambda t: [("calmo", rng.random()), ("agitado", 0.9 if 10 < t < 20 else 0.2)],
        )
        return changes, player.calls

    assert once() == once()


def test_clock_jump_and_zero_transition():
    m, clock, player = make()
    m.go("agitado")
    clock.advance(10.0)
    m.update()
    assert player.current["speed"] == pytest.approx(1.25)
    m2, clock2, player2 = make(MoodConfig(transition=0.0))
    m2.go("calmo")
    clock2.advance(DT)
    m2.update()
    assert player2.current["speed"] == pytest.approx(0.85)


# --- US3: ajustes (SC-006) -------------------------------------------------------


def test_adjustments_combine_with_base():
    m, clock, player = make()
    m.go("calmo")
    clock.advance(5)
    m.adjust("speed", 1.2)
    m.adjust("tone", 0.2)
    m.adjust("reverb", 0.3)
    m.update()
    assert player.current["speed"] == pytest.approx(0.85 * 1.2)
    assert player.current["tone"] == pytest.approx(-0.1)
    assert player.current["reverb"] == pytest.approx(0.8)
    m.adjust("volume", 0.5)  # nenhum estado define volume: neutro do player × ajuste
    clock.advance(DT)
    m.update()
    assert player.current["volume"] == pytest.approx(0.8 * 0.5)


def test_extreme_combinations_never_leave_the_player_range():
    extremes = [
        MoodState("baixo", speed=md.SPEED_MIN, tone=-1, resonance=md.RESONANCE_MIN,
                  pitch=md.PITCH_MIN, reverb=0, compression=0, volume=0),
        MoodState("alto", speed=md.SPEED_MAX, tone=1, resonance=md.RESONANCE_MAX,
                  pitch=md.PITCH_MAX, reverb=1, compression=1, volume=0.8),
    ]
    m, clock, player = make(states=extremes, max_volume=0.8)
    for state in ("alto", "baixo", "alto"):
        m.go(state)
        for mul, add in ((4.0, 1.0), (0.01, -1.0), (1.0, 0.0)):
            for p in PARAMS:
                m.adjust(p, mul if p in {"speed", "pitch", "volume", "resonance"} else add)
            run(m, clock, 1.0)
    assert player.clamps == 0
    assert player.current["volume"] <= 0.8


def test_invalid_adjustments_are_ignored():
    m, clock, player = make()
    m.adjust("speed", float("nan"))
    m.adjust("speed", 0.0)
    m.adjust("volume", -1.0)
    with pytest.raises(TypeError):
        m.adjust("speed", None)
    assert m.status().invalid_adjustments == 3
    clock.advance(DT)
    m.update()
    assert player.current["speed"] == 1.0
    assert "volume" not in player.current


# --- US4: controle e status -----------------------------------------------------


def test_go_holds_until_release():
    m, clock, _ = make()
    c = m.go("calmo")
    assert (c.current, c.reason) == ("calmo", ChangeReason.FORCED)
    assert m.go("calmo") is None
    assert run(m, clock, 10, lambda t: [("agitado", 0.95)]) == []
    assert m.state == "calmo" and m.status().manual
    m.release()
    changes = run(m, clock, 2, lambda t: [("agitado", 0.95)])
    assert changes[0].current == "agitado"
    m.release()
    changes = run(m, clock, 6)
    assert changes[-1].reason == ChangeReason.NO_ESTIMATES


def test_status_is_readable():
    m, clock, _ = make()
    run(m, clock, 0.5, lambda t: [("agitado", 0.8), ("calmo", 0.3)])
    s = m.status()
    assert s.state == "neutro" and not s.manual
    assert s.candidate == "agitado"
    assert s.candidate_for == pytest.approx(0.5 - DT, abs=1e-6)
    assert set(s.confidences) == {"agitado", "calmo"}
    text = str(s)
    for part in ("mood neutro (auto)", "candidato agitado", "conf agitado=0.80", "ignorados 0/0/0"):
        assert part in text
    run(m, clock, 2, lambda t: [("agitado", 0.8)])
    s = m.status()
    assert s.last_change.current == "agitado"
    assert 0.0 < s.transition < 1.0
    assert str(s.last_change).startswith("neutro -> agitado (estimate")


# --- desempenho (SC-005) -------------------------------------------------------------


def _frame_times():
    states = [MoodState(f"s{i}", speed=0.5 + i * 0.1, tone=i / 10 - 0.5, reverb=i / 10)
              for i in range(10)]
    m, clock, _ = make(states=states)
    rng = random.Random(1)
    times = []
    for _ in range(60 * FPS):
        clock.advance(DT)
        t = time.perf_counter()
        for _ in range(5):
            m.observe(f"s{rng.randrange(10)}", rng.random())
        m.adjust("speed", 0.8 + rng.random() * 0.4)
        m.update()
        times.append(time.perf_counter() - t)
    return times


def test_update_is_fast():
    # 10 estados, 5 rótulos e um ajuste por quadro, 60 s a 30 quadros/s (SC-005).
    # O mesmo roteiro roda 3 vezes e cada quadro conta o menor tempo: tira as
    # preempções do sistema (picos isolados no WSL) e mantém o pior caso do código.
    runs = [_frame_times() for _ in range(3)]
    per_frame = [min(ts) for ts in zip(*runs)]
    worst = max(per_frame)
    assert worst <= 1e-3, f"pior quadro {worst * 1e3:.3f} ms"


# --- player real (FAIL-003, SAFE-001) -------------------------------------------------


def test_with_real_player():
    from conftest import open_or_skip

    p = open_or_skip()
    try:
        p.play()
        m = MoodMachine(p, STATES, "neutro", config=MoodConfig(transition=0.3))
        m.go("agitado")
        end = time.monotonic() + 1.0
        while time.monotonic() < end:
            m.update()
            time.sleep(DT)
        s = p.status()
        assert s.speed_target == pytest.approx(1.25)
        assert s.tone_target == pytest.approx(0.4)
        assert s.compression_target == pytest.approx(0.7)
        assert s.speed_clamps == s.tone_clamps == s.compression_clamps == 0
        p.stop()
        m.go("calmo")
        for _ in range(10):
            m.update()  # player parado: não lança
            time.sleep(DT)
    finally:
        p.stop()
