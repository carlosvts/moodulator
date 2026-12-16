"""Lógica de controle da demo (D-51): a altura da mão ajusta o parâmetro que o
teclado escolhe (v velocidade, p tom, t timbre, r reverb). Ao trocar de
parâmetro, o anterior fica no valor em que parou (os efeitos se somam); sem
mão, o parâmetro escolhido volta ao original em ~2,5 s; x volta tudo ao
original. As teclas 1/2/3 aplicam um humor (máquina de estados, spec 010) e a
mão ajusta por cima; c liga/desliga a compressão (spec 009).

Tudo aqui é puro (sem câmera, sem áudio, sem relógio próprio): recebe números
e devolve números. Por isso dá para testar com pytest e repetir o mesmo
resultado com o mesmo vídeo.
"""

from __future__ import annotations

import math
from dataclasses import dataclass
from typing import Callable

# Landmarks do MediaPipe que formam a palma: pulso e a base de três dedos.
PALM_POINTS = (0, 5, 9, 17)

# Margem: a altura útil vai de 15 % a 85 % do quadro, para os extremos serem
# alcançáveis sem a mão sair da imagem.
MARGIN = 0.15


def _clip01(x: float) -> float:
    return min(1.0, max(0.0, x))


def palm_center(landmarks) -> tuple[float, float]:
    """Centro da palma em coordenadas normalizadas (x, y), y crescendo para baixo."""
    xs = [landmarks[i].x for i in PALM_POINTS]
    ys = [landmarks[i].y for i in PALM_POINTS]
    return sum(xs) / len(xs), sum(ys) / len(ys)


def palm_height(landmarks) -> float:
    """Altura da palma no quadro: 0 = embaixo, 1 = em cima (com margem)."""
    _, y = palm_center(landmarks)
    return _clip01((1.0 - y - MARGIN) / (1.0 - 2 * MARGIN))


# --- Suavização (marco 5) -------------------------------------------------------


class OneEuroFilter:
    """Filtro One Euro (Casiez et al., 2012).

    Parado: corte baixo (min_cutoff) -> remove tremor.
    Em movimento: o corte sobe com a velocidade (beta) -> pouco atraso.
    """

    def __init__(self, min_cutoff: float = 1.0, beta: float = 0.5, d_cutoff: float = 1.0):
        self.min_cutoff = min_cutoff
        self.beta = beta
        self.d_cutoff = d_cutoff
        self._x: float | None = None
        self._dx = 0.0
        self._t: float | None = None

    @staticmethod
    def _alpha(cutoff: float, dt: float) -> float:
        tau = 1.0 / (2.0 * math.pi * cutoff)
        return 1.0 / (1.0 + tau / dt)

    def reset(self, x: float, t: float) -> None:
        """Recomeça a partir de x no instante t (sem velocidade acumulada)."""
        self._x = x
        self._dx = 0.0
        self._t = t

    def __call__(self, t: float, x: float) -> float:
        if self._x is None or self._t is None:
            self.reset(x, t)
            return x
        dt = t - self._t
        if dt <= 0.0:
            return self._x
        dx = (x - self._x) / dt
        self._dx += self._alpha(self.d_cutoff, dt) * (dx - self._dx)
        cutoff = self.min_cutoff + self.beta * abs(self._dx)
        self._x += self._alpha(cutoff, dt) * (x - self._x)
        self._t = t
        return self._x


class SmoothedAxis:
    """A altura da mão (0..1, ou None sem mão) suavizada e segura.

    Seguindo -> (sem mão) Segurando por HOLD_S -> Voltando para `neutral` em
    RETURN_S -> Neutro. Quando a mão volta, o filtro recomeça do valor atual,
    sem salto. `start` permite começar fora do neutro (troca de parâmetro).
    """

    HOLD_S = 0.5
    RETURN_S = 2.0
    # Limite de variação (SAFE-002), independente do filtro: o valor anda no
    # máximo MAX_RATE por segundo (a faixa inteira em ~0,33 s).
    MAX_RATE = 3.0

    def __init__(self, neutral: float = 0.5, start: float | None = None, filt=None):
        self.neutral = neutral
        self._filter = filt or OneEuroFilter()
        self._v = neutral if start is None else _clip01(start)
        self._v_lost = self._v
        self._visible = False
        self._last_seen: float | None = None
        self._last_t: float | None = None

    @property
    def value(self) -> float:
        return self._v

    @property
    def visible(self) -> bool:
        return self._visible

    def update(self, t: float, v: float | None) -> float:
        if v is not None and not math.isnan(v):
            if not self._visible:
                # (Re)começa do ponto atual: nunca salta para a nova leitura.
                self._filter.reset(self._v, self._last_t if self._last_t is not None else t)
            target = _clip01(self._filter(t, _clip01(v)))
            self._v = self._limit_rate(t, target)
            self._visible = True
            self._last_seen = t
        else:
            if self._visible:
                self._v_lost = self._v
            self._visible = False
            if self._last_seen is None:
                self._last_seen = t  # sem mão desde o início: conta a partir de agora
                self._v_lost = self._v
            elapsed = t - self._last_seen
            if elapsed > self.HOLD_S:
                k = min(1.0, (elapsed - self.HOLD_S) / self.RETURN_S)
                self._v = self._v_lost + (self.neutral - self._v_lost) * k
        self._last_t = t
        return self._v

    def _limit_rate(self, t: float, target: float) -> float:
        if self._last_t is None:
            return self._v
        max_step = self.MAX_RATE * max(0.0, t - self._last_t)
        return self._v + min(max_step, max(-max_step, target - self._v))


# --- Altura -> valor de cada parâmetro -----------------------------------------

SPEED_MIN, SPEED_MAX = 0.5, 2.0  # D-40
PITCH_SEMITONES = 12.0  # D-44: ±12 semitons
PITCH_DEAD_ZONE = 1.0  # |semitons| < 1 vira 0: mão "no meio" não desafina
TONE_DEAD_ZONE = 0.15  # |timbre| < 0,15 vira 0: mão "no meio" não filtra


def height_to_speed(h: float) -> float:
    """0 -> 0,5; 0,5 -> 1,0; 1 -> 2,0 (exponencial: dobrar e dividir ficam simétricos)."""
    return min(SPEED_MAX, max(SPEED_MIN, 2.0 ** (2.0 * _clip01(h) - 1.0)))


def speed_to_height(s: float) -> float:
    return _clip01((math.log2(s) + 1.0) / 2.0)


def height_to_pitch(h: float) -> float:
    """0 -> -12 st (0,5); 0,5 -> original; 1 -> +12 st (2,0). Zona morta de ±1 st."""
    st = (2.0 * _clip01(h) - 1.0) * PITCH_SEMITONES
    if abs(st) < PITCH_DEAD_ZONE:
        st = 0.0
    return 2.0 ** (st / 12.0)


def pitch_to_height(p: float) -> float:
    return _clip01((12.0 * math.log2(p) / PITCH_SEMITONES + 1.0) / 2.0)


def height_to_tone(h: float) -> float:
    """0 -> -1 (abafado); 0,5 -> 0 (original, com zona morta); 1 -> +1 (brilhante)."""
    tone = 2.0 * _clip01(h) - 1.0
    return 0.0 if abs(tone) < TONE_DEAD_ZONE else tone


def tone_to_height(t: float) -> float:
    return _clip01((t + 1.0) / 2.0)


def height_to_reverb(h: float) -> float:
    """0 -> seco; 1 -> salão grande."""
    return _clip01(h)


@dataclass(frozen=True)
class Param:
    """Um parâmetro que a mão pode controlar."""

    key: str  # tecla que o escolhe
    label: str  # nome na janela
    original: float  # valor de quando a música abre
    from_height: Callable[[float], float]
    to_height: Callable[[float], float]

    def show(self, name: str, v: float) -> str:
        if name == "speed":
            return f"{v:.2f}x"
        if name == "pitch":
            return f"{12 * math.log2(v):+.0f} st"
        if name == "tone":
            return f"{v:+.2f}"
        return f"{v:.2f}"


#: Parâmetros na ordem da janela (D-51). Nomes iguais aos de moodulator.mood.
PARAMS = {
    "speed": Param("v", "speed", 1.0, height_to_speed, speed_to_height),
    "pitch": Param("p", "pitch", 1.0, height_to_pitch, pitch_to_height),
    "tone": Param("t", "tone", 0.0, height_to_tone, tone_to_height),
    "reverb": Param("r", "reverb", 0.0, height_to_reverb, lambda r: _clip01(r)),
}

#: Tecla -> parâmetro.
PARAM_KEYS = {p.key: name for name, p in PARAMS.items()}

#: Tecla que volta todos os parâmetros ao original.
RESET_KEY = "x"


class HandParams:
    """Altura da mão + parâmetro escolhido -> valores de todos os parâmetros.

    - Só o parâmetro escolhido segue a mão; os outros ficam onde pararam.
    - Ao escolher outro parâmetro, o eixo começa na altura que corresponde ao
      valor atual dele e anda (suave, com limite de taxa) até a mão.
    - Sem mão, o escolhido volta ao original em ~2,5 s (HOLD_S + RETURN_S).
    """

    def __init__(self, selected: str = "speed"):
        self.values = {name: p.original for name, p in PARAMS.items()}
        self.selected = selected
        self._axis = self._new_axis(selected)

    def _new_axis(self, name: str) -> SmoothedAxis:
        p = PARAMS[name]
        return SmoothedAxis(neutral=p.to_height(p.original), start=p.to_height(self.values[name]))

    @property
    def height(self) -> float:
        return self._axis.value

    @property
    def hand_visible(self) -> bool:
        return self._axis.visible

    def select(self, name: str) -> None:
        if name not in PARAMS:
            raise ValueError(f"parâmetro desconhecido: {name!r}")
        if name != self.selected:
            self.selected = name
            self._axis = self._new_axis(name)

    def reset(self) -> None:
        """Tecla x: todos os parâmetros voltam ao original (o escolhido continua escolhido)."""
        self.values = {name: p.original for name, p in PARAMS.items()}
        self._axis = self._new_axis(self.selected)

    def update(self, t: float, h: float | None) -> dict[str, float]:
        """Altura da mão (0..1) ou None + instante -> valores de todos os parâmetros."""
        v = self._axis.update(t, h)
        self.values[self.selected] = PARAMS[self.selected].from_height(v)
        return dict(self.values)


# --- Humores por tecla (spec 010) -----------------------------------------------

#: Nome do estado neutro da demo (sem valores: o som da abertura).
MOOD_NEUTRAL = "neutro"

#: Humores da demo (D-47), moderados (AUD-006). Viram moodulator.mood.MoodState.
#: A mão ajusta por cima (velocidade e tom multiplicam; timbre e reverb somam).
MOOD_STATES = {
    "calmo": {"speed": 0.85, "tone": -0.3, "reverb": 0.5},
    "alegre": {"speed": 1.1, "pitch": 2 ** (2 / 12), "tone": 0.2},
    "agitado": {"speed": 1.25, "tone": 0.4, "compression": 0.7},
}

#: Tecla -> humor; a tecla 0 volta ao neutro.
MOOD_KEYS = {"1": "calmo", "2": "alegre", "3": "agitado"}
MOOD_AUTO_KEY = "0"


# --- Compressão por tecla (spec 009) -------------------------------------------

#: Valor da compressão quando a tecla liga (D-46).
COMPRESSION_ON = 0.7


def toggle_compression(current: float) -> float:
    """Tecla c: desligada -> COMPRESSION_ON; qualquer valor > 0 -> 0."""
    return 0.0 if current > 0.0 else COMPRESSION_ON
