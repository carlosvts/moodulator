"""Lógica de controle da demo: altura da mão -> velocidade da música.

Tudo aqui é puro (sem câmera, sem áudio, sem relógio próprio): recebe números
e devolve números. Por isso dá para testar com pytest e repetir o mesmo
resultado com o mesmo vídeo (SC-007).
"""

from __future__ import annotations

import math

# Faixa de velocidade da demo (D-40). O core limita de novo em 0,25..4,0.
SPEED_MIN = 0.5
SPEED_MAX = 2.0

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
    height = 1.0 - y
    return _clip01((height - MARGIN) / (1.0 - 2 * MARGIN))


def height_to_speed(h: float) -> float:
    """0 -> 0,5; 0,5 -> 1,0; 1 -> 2,0. Exponencial: dobrar e reduzir à metade
    ficam à mesma distância do meio."""
    if math.isnan(h):
        return 1.0
    speed = 2.0 ** (2.0 * _clip01(h) - 1.0)
    return min(SPEED_MAX, max(SPEED_MIN, speed))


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


class HandSpeedController:
    """Leitura da mão (ou None) + instante -> velocidade a pedir.

    Estados (data-model.md): Seguindo -> (sem mão) Segurando por HOLD_S ->
    Voltando para o meio em RETURN_S -> Neutro. Quando a mão volta, o filtro
    recomeça da altura atual, sem salto.
    """

    HOLD_S = 0.5
    RETURN_S = 2.0
    NEUTRAL = 0.5
    # Limite de variação da altura (SAFE-002), independente do filtro: o One
    # Euro quase não suaviza movimentos rápidos; aqui a altura anda no máximo
    # MAX_RATE por segundo (quadro inteiro em ~0,33 s; a 30 Hz, ~15 % de
    # velocidade por quadro). A rampa do core suaviza por cima.
    MAX_RATE = 3.0

    def __init__(self, filt: OneEuroFilter | None = None):
        self._filter = filt or OneEuroFilter()
        self._h = self.NEUTRAL
        self._h_lost = self.NEUTRAL  # altura quando a mão sumiu
        self._visible = False
        self._last_seen: float | None = None
        self._last_t: float | None = None

    @property
    def height(self) -> float:
        return self._h

    @property
    def hand_visible(self) -> bool:
        return self._visible

    def update(self, t: float, h: float | None) -> float:
        if h is not None and not math.isnan(h):
            if not self._visible:
                # (Re)começa do ponto atual: nunca salta para a nova leitura.
                start_t = self._last_t if self._last_t is not None else t
                self._filter.reset(self._h, start_t)
            target = _clip01(self._filter(t, _clip01(h)))
            self._h = self._limit_rate(t, target)
            self._visible = True
            self._last_seen = t
        else:
            if self._visible:
                self._h_lost = self._h
            self._visible = False
            if self._last_seen is not None:
                elapsed = t - self._last_seen
                if elapsed > self.HOLD_S:
                    k = min(1.0, (elapsed - self.HOLD_S) / self.RETURN_S)
                    self._h = self._h_lost + (self.NEUTRAL - self._h_lost) * k
        self._last_t = t
        return height_to_speed(self._h)

    def _limit_rate(self, t: float, target: float) -> float:
        if self._last_t is None:
            return self._h
        max_step = self.MAX_RATE * max(0.0, t - self._last_t)
        return self._h + min(max_step, max(-max_step, target - self._h))
