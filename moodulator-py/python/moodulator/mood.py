"""Máquina de estados de humor (spec 010, D-16/D-47).

O core em Rust só modula áudio; quem reage à pessoa é esta máquina, em Python.
Você define estados ("humores") com o som de cada um, informa a cada quadro as
estimativas do seu detector (``observe("alegre", 0.8)``) e chama ``update()``.
A máquina:

- só troca de estado com estimativa firme (histerese: entra com confiança
  >= ``enter`` sustentada por ``confirm`` s; o estado atual cai para o neutro
  abaixo de ``exit``), fica pelo menos ``min_stay`` s em cada estado e volta ao
  neutro quando as estimativas param de chegar (``no_estimates`` s);
- faz cada troca como uma transição gradual (``transition`` s) dos parâmetros
  do player;
- combina a base do estado com ajustes do seu código (``adjust``): velocidade,
  tom, volume e ressonância multiplicam; timbre, reverb e compressão somam;
- pode ser forçada (``go``) e devolvida ao automático (``release``).

Rótulos e confianças são **estimativas** do seu detector, não fatos sobre a
pessoa (princípio III). A máquina guarda só a última estimativa de cada rótulo,
em memória, por poucos segundos; nada vai para o disco. Se o seu projeto
guardar rótulos, faça isso só com consentimento de quem está sendo observado.

Exemplo::

    import moodulator
    from moodulator.mood import MoodMachine, MoodState

    player = moodulator.Player.open("musica.mp3")
    mood = MoodMachine(player, [
        MoodState("calmo", speed=0.85, reverb=0.5),
        MoodState("agitado", speed=1.25, compression=0.7),
    ])
    player.play()
    while True:
        for label, conf in detector.read():  # estimativas do seu detector
            mood.observe(label, conf)
        if change := mood.update():
            print(change)

Sem thread nem temporizador: nada acontece fora de ``update()``. O relógio é
injetável (``clock=``), então tudo é determinístico e testável sem áudio.
"""

from __future__ import annotations

import math
import numbers
import sys
import time
from dataclasses import dataclass, fields
from enum import Enum
from typing import Callable, Iterable

from . import _core

__all__ = [
    "MoodMachine",
    "MoodState",
    "MoodConfig",
    "MoodChange",
    "ChangeReason",
    "MoodStatus",
    "PARAMS",
]

# Teto absoluto de volume do player (D-19); o teto real é status().max_volume.
_VOLUME_LIMIT = 4.0


@dataclass(frozen=True)
class _Param:
    setter: str
    lo: float
    hi: float
    mode: str  # "mul": base × ajuste (ajuste neutro 1); "add": base + ajuste (neutro 0)
    interp: str  # "log" (razões) ou "lin"
    status_field: str  # de onde vem o valor neutro, se nenhum estado define


_PARAMS: dict[str, _Param] = {
    "speed": _Param("set_speed", _core.SPEED_MIN, _core.SPEED_MAX, "mul", "log", "speed_target"),
    "volume": _Param("set_volume", 0.0, _VOLUME_LIMIT, "mul", "lin", "volume_target"),
    "tone": _Param("set_tone", _core.TONE_MIN, _core.TONE_MAX, "add", "lin", "tone_target"),
    "resonance": _Param(
        "set_resonance", _core.RESONANCE_MIN, _core.RESONANCE_MAX, "mul", "log", "resonance"
    ),
    "pitch": _Param("set_pitch", _core.PITCH_MIN, _core.PITCH_MAX, "mul", "log", "pitch_target"),
    "reverb": _Param("set_reverb", _core.REVERB_MIN, _core.REVERB_MAX, "add", "lin", "reverb_target"),
    "compression": _Param(
        "set_compression",
        _core.COMPRESSION_MIN,
        _core.COMPRESSION_MAX,
        "add",
        "lin",
        "compression_target",
    ),
}

#: Parâmetros que a máquina controla, na ordem em que são enviados.
PARAMS: tuple[str, ...] = tuple(_PARAMS)


def _is_number(x) -> bool:
    return isinstance(x, numbers.Real) and not isinstance(x, bool)


@dataclass(frozen=True)
class MoodState:
    """Um humor: nome e valores-base para alguns parâmetros do player.

    ``None`` = o estado não define o parâmetro (vale o valor neutro). Faixas:
    as do player (``moodulator.SPEED_MIN`` etc.; volume 0..max_volume).
    """

    name: str
    speed: float | None = None
    volume: float | None = None
    tone: float | None = None
    resonance: float | None = None
    pitch: float | None = None
    reverb: float | None = None
    compression: float | None = None

    def __post_init__(self):
        if not isinstance(self.name, str) or not self.name.strip():
            raise ValueError(f"estado precisa de um nome não vazio, recebeu {self.name!r}")
        for p, spec in _PARAMS.items():
            v = getattr(self, p)
            if v is None:
                continue
            if not _is_number(v):
                raise ValueError(f"estado {self.name!r}: {p} precisa ser número, recebeu {v!r}")
            v = float(v)
            if not math.isfinite(v) or not spec.lo <= v <= spec.hi:
                raise ValueError(
                    f"estado {self.name!r}: {p} = {v} fora da faixa {spec.lo:g}..{spec.hi:g}"
                )
            object.__setattr__(self, p, v)

    def values(self) -> dict[str, float]:
        """Parâmetros que este estado define."""
        return {p: getattr(self, p) for p in PARAMS if getattr(self, p) is not None}


@dataclass(frozen=True)
class MoodConfig:
    """Limiares e tempos (segundos). Padrões "calmos" (D-47)."""

    enter: float = 0.6
    """Confiança para um rótulo virar candidato."""
    exit: float = 0.4
    """Abaixo disso, o estado atual cai para o neutro (histerese)."""
    confirm: float = 1.0
    """Quanto tempo o candidato (ou a queda abaixo de exit) precisa durar."""
    min_stay: float = 3.0
    """Tempo mínimo em cada estado antes de uma troca automática."""
    no_estimates: float = 2.0
    """Validade de uma estimativa; sem nenhuma válida, volta ao neutro."""
    transition: float = 2.0
    """Duração da transição entre os sons de dois estados."""

    def __post_init__(self):
        for f in fields(self):
            v = getattr(self, f.name)
            if not _is_number(v) or not math.isfinite(v):
                raise ValueError(f"MoodConfig.{f.name} precisa ser número finito, recebeu {v!r}")
            object.__setattr__(self, f.name, float(v))
        if not 0.0 < self.enter <= 1.0:
            raise ValueError(f"MoodConfig.enter precisa estar em (0, 1], recebeu {self.enter}")
        if not 0.0 <= self.exit < self.enter:
            raise ValueError(
                f"MoodConfig.exit precisa estar em [0, enter), recebeu {self.exit} (enter {self.enter})"
            )
        for name in ("confirm", "min_stay", "transition"):
            if getattr(self, name) < 0.0:
                raise ValueError(f"MoodConfig.{name} não pode ser negativo")
        if self.no_estimates <= 0.0:
            raise ValueError("MoodConfig.no_estimates precisa ser > 0")


class ChangeReason(Enum):
    """Por que a máquina trocou de estado."""

    ESTIMATE = "estimate"
    """Um rótulo ficou firme acima de enter."""
    BELOW_EXIT = "below_exit"
    """A confiança do estado atual ficou abaixo de exit."""
    NO_ESTIMATES = "no_estimates"
    """Nenhuma estimativa válida chegou (detector parado ou sem pessoa)."""
    FORCED = "forced"
    """go() pelo código ou por uma tecla."""


@dataclass(frozen=True)
class MoodChange:
    """Uma troca de estado (devolvida por update() e go())."""

    previous: str
    current: str
    reason: ChangeReason
    time: float

    def __str__(self) -> str:
        return f"{self.previous} -> {self.current} ({self.reason.value}, t={self.time:.2f})"


@dataclass(frozen=True)
class MoodStatus:
    """Retrato da máquina. Rótulos e confianças são estimativas, não fatos."""

    state: str
    manual: bool
    candidate: str | None
    candidate_for: float
    confidences: dict[str, float]
    transition: float
    values: dict[str, float]
    last_change: MoodChange | None
    unknown_labels: int
    invalid_estimates: int
    invalid_adjustments: int

    def __str__(self) -> str:
        mode = "manual" if self.manual else "auto"
        parts = [f"mood {self.state} ({mode}) {self.transition * 100:3.0f}%"]
        if self.candidate is not None:
            parts.append(f"candidato {self.candidate} {self.candidate_for:.1f}s")
        if self.confidences:
            conf = " ".join(f"{k}={v:.2f}" for k, v in self.confidences.items())
            parts.append(f"conf {conf}")
        parts.append(
            f"ignorados {self.unknown_labels}/{self.invalid_estimates}/{self.invalid_adjustments}"
        )
        return " | ".join(parts)


def _smoothstep(p: float) -> float:
    return p * p * (3.0 - 2.0 * p)


def _interp(a: float, b: float, s: float, mode: str) -> float:
    if s >= 1.0:
        return b
    if mode == "log":
        return math.exp(math.log(a) + (math.log(b) - math.log(a)) * s)
    return a + (b - a) * s


class MoodMachine:
    """Máquina de estados de humor ligada a um player.

    - ``states``: os humores (sem o neutro).
    - ``neutral``: o estado de repouso; um ``MoodState`` (pode definir valores)
      ou só o nome. Parâmetros que ele não define voltam ao valor que o player
      tinha quando a máquina foi criada.
    - ``config``: limiares e tempos (``MoodConfig``).
    - ``clock``: função que devolve o tempo em segundos (padrão
      ``time.monotonic``); injete um relógio falso nos testes.

    Erros de definição dão ``ValueError`` aqui, nunca durante a música.
    """

    def __init__(
        self,
        player,
        states: Iterable[MoodState],
        neutral: MoodState | str = "neutral",
        *,
        config: MoodConfig | None = None,
        clock: Callable[[], float] = time.monotonic,
    ):
        config = MoodConfig() if config is None else config
        if not isinstance(config, MoodConfig):
            raise TypeError("config precisa ser um MoodConfig")
        if isinstance(neutral, str):
            neutral = MoodState(neutral)
        if not isinstance(neutral, MoodState):
            raise TypeError("neutral precisa ser um MoodState ou um nome")
        states = list(states)
        for s in states:
            if not isinstance(s, MoodState):
                raise TypeError(f"estados precisam ser MoodState, recebeu {s!r}")
        names = [s.name for s in states]
        if neutral.name in names:
            raise ValueError(f"o estado {neutral.name!r} tem o mesmo nome do neutro")
        dup = {n for n in names if names.count(n) > 1}
        if dup:
            raise ValueError(f"nomes de estado repetidos: {sorted(dup)}")

        self._player = player
        self._config = config
        self._clock = clock
        self._neutral = neutral.name
        # Ordem de definição: desempata candidatos (determinismo).
        self._states: dict[str, MoodState] = {s.name: s for s in states}
        self._states[neutral.name] = neutral

        st = player.status()
        self._max_volume = float(st.max_volume)
        for s in self._states.values():
            if s.volume is not None and s.volume > self._max_volume:
                raise ValueError(
                    f"estado {s.name!r}: volume {s.volume} acima do max_volume do player "
                    f"({self._max_volume:g})"
                )
        nv = neutral.values()
        self._neutral_values = {
            p: nv.get(p, float(getattr(st, spec.status_field))) for p, spec in _PARAMS.items()
        }
        self._controlled = {p for s in self._states.values() for p in s.values()}

        self._state = neutral.name
        self._manual = False
        self._entered_at = -math.inf
        self._candidate: str | None = None
        self._candidate_since = 0.0
        self._below_since: float | None = None
        self._estimates: dict[str, tuple[float, float]] = {}
        self._adjust: dict[str, float] = {}
        self._start = self._base_values(neutral.name)
        self._end = dict(self._start)
        self._t0 = -math.inf
        self._last_t: float | None = None
        self._last_sent: dict[str, float] = {}
        self._last_change: MoodChange | None = None
        self._unknown = 0
        self._invalid_est = 0
        self._invalid_adj = 0
        self._warned: set = set()

    # -- entrada -------------------------------------------------------------

    def observe(self, label: str, confidence: float) -> None:
        """Informa uma estimativa do detector: rótulo e confiança 0..1.

        Pode ser chamado várias vezes por quadro. Rótulo desconhecido ou
        confiança NaN/infinita: ignorado, com aviso único e contagem no status.
        Fora de 0..1: limitado. Não envia nada ao player (isso é o update()).
        """
        if label not in self._states:
            self._unknown += 1
            self._warn_once(("label", label), f"mood: rótulo desconhecido {label!r}; ignorado")
            return
        if not _is_number(confidence):
            raise TypeError(f"confiança precisa ser número, recebeu {confidence!r}")
        conf = float(confidence)
        if not math.isfinite(conf):
            self._invalid_est += 1
            self._warn_once(("conf",), f"mood: confiança inválida ({conf}); estimativa ignorada")
            return
        self._estimates[label] = (min(1.0, max(0.0, conf)), self._clock())

    def adjust(self, param: str, value: float) -> None:
        """Ajuste do seu código sobre a base do estado (ex.: um gesto).

        speed, pitch, volume, resonance: multiplicam (neutro 1.0).
        tone, reverb, compression: somam (neutro 0.0).
        O resultado é limitado à faixa do player. Vale a partir do próximo update().
        """
        spec = _PARAMS.get(param)
        if spec is None:
            raise ValueError(f"parâmetro desconhecido {param!r}; use um de {', '.join(PARAMS)}")
        if not _is_number(value):
            raise TypeError(f"ajuste precisa ser número, recebeu {value!r}")
        v = float(value)
        if not math.isfinite(v) or (spec.mode == "mul" and v <= 0.0):
            self._invalid_adj += 1
            self._warn_once(("adjust", param), f"mood: ajuste inválido de {param} ({v}); ignorado")
            return
        self._adjust[param] = v
        self._controlled.add(param)

    # -- comandos ------------------------------------------------------------

    def go(self, state: str) -> MoodChange | None:
        """Força um estado agora e entra em modo manual (estimativas não trocam
        mais o estado até release()). Devolve a troca, ou None se já estava nele."""
        if state not in self._states:
            raise ValueError(f"estado desconhecido {state!r}; estados: {', '.join(self._states)}")
        self._manual = True
        if state == self._state:
            return None
        return self._switch(state, ChangeReason.FORCED, self._clock())

    def release(self) -> None:
        """Devolve o controle às estimativas (modo automático)."""
        self._manual = False
        self._candidate = None
        self._below_since = None

    def update(self) -> MoodChange | None:
        """Aplica as regras e a transição e envia ao player o que mudou.

        Chame uma vez por quadro. Devolve a troca que aconteceu agora, ou None.
        Nunca lança por estado do player (parado, terminado, sem dispositivo).
        """
        now = self._clock()
        if self._last_t is not None and now <= self._last_t:
            return None
        self._last_t = now
        change = None if self._manual else self._decide(now)
        self._send(now)
        return change

    # -- leitura -------------------------------------------------------------

    @property
    def state(self) -> str:
        """Estado atual."""
        return self._state

    def status(self) -> MoodStatus:
        """Retrato atual: estado, modo, candidato, confianças, transição, valores."""
        now = self._clock()
        return MoodStatus(
            state=self._state,
            manual=self._manual,
            candidate=self._candidate,
            candidate_for=(now - self._candidate_since) if self._candidate is not None else 0.0,
            confidences=self._valid(now),
            transition=self._progress(now),
            values=dict(self._last_sent),
            last_change=self._last_change,
            unknown_labels=self._unknown,
            invalid_estimates=self._invalid_est,
            invalid_adjustments=self._invalid_adj,
        )

    # -- interno -------------------------------------------------------------

    def _valid(self, now: float) -> dict[str, float]:
        limit = self._config.no_estimates
        return {k: c for k, (c, t) in self._estimates.items() if now - t <= limit}

    def _decide(self, now: float) -> MoodChange | None:
        cfg = self._config
        valid = self._valid(now)
        current = valid.get(self._state, 0.0)

        best, best_v = None, 0.0
        for name in self._states:
            if name == self._state:
                continue
            v = valid.get(name)
            if v is None or v < cfg.enter or v <= current:
                continue
            if best is None or v > best_v or (v == best_v and name == self._candidate):
                best, best_v = name, v
        if best != self._candidate:
            self._candidate = best
            self._candidate_since = now

        stay_ok = now - self._entered_at >= cfg.min_stay
        if best is not None and now - self._candidate_since >= cfg.confirm and stay_ok:
            return self._switch(best, ChangeReason.ESTIMATE, now)

        if self._state == self._neutral:
            self._below_since = None
            return None
        if current < cfg.exit:
            if self._below_since is None:
                self._below_since = now
        else:
            self._below_since = None
        if stay_ok and self._below_since is not None and now - self._below_since >= cfg.confirm:
            return self._switch(self._neutral, ChangeReason.BELOW_EXIT, now)
        if stay_ok and not valid:
            return self._switch(self._neutral, ChangeReason.NO_ESTIMATES, now)
        return None

    def _switch(self, new: str, reason: ChangeReason, now: float) -> MoodChange:
        self._start = self._base_at(now)
        self._end = self._base_values(new)
        self._t0 = now
        change = MoodChange(self._state, new, reason, now)
        self._state = new
        self._entered_at = now
        self._candidate = None
        self._below_since = None
        self._last_change = change
        return change

    def _base_values(self, state: str) -> dict[str, float]:
        defined = self._states[state].values()
        return {p: defined.get(p, self._neutral_values[p]) for p in PARAMS}

    def _progress(self, now: float) -> float:
        dur = self._config.transition
        if dur <= 0.0 or now - self._t0 >= dur:
            return 1.0
        return max(0.0, (now - self._t0) / dur)

    def _base_at(self, now: float) -> dict[str, float]:
        s = _smoothstep(self._progress(now))
        return {
            p: _interp(self._start[p], self._end[p], s, _PARAMS[p].interp) for p in PARAMS
        }

    def _final(self, p: str, base: float) -> float:
        spec = _PARAMS[p]
        adj = self._adjust.get(p)
        v = base
        if adj is not None:
            v = base * adj if spec.mode == "mul" else base + adj
        hi = self._max_volume if p == "volume" else spec.hi
        return min(hi, max(spec.lo, v))

    def _send(self, now: float) -> None:
        base = self._base_at(now)
        for p in PARAMS:
            if p not in self._controlled:
                continue
            v = self._final(p, base[p])
            last = self._last_sent.get(p)
            if last is None or abs(v - last) > 1e-6:
                getattr(self._player, _PARAMS[p].setter)(v)
                self._last_sent[p] = v

    def _warn_once(self, key, msg: str) -> None:
        if key in self._warned:
            return
        self._warned.add(key)
        print(f"MOODULATOR[WARN]: {msg}", file=sys.stderr, flush=True)
