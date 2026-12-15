"""Lógica de controle da demo: altura da mão -> velocidade da música;
posição horizontal -> timbre (spec 006); pinça polegar-indicador -> tom (spec 007);
altura da segunda mão -> reverb (spec 008); tecla c -> compressão (spec 009);
teclas 1/2/3/0 -> humores da máquina de estados (spec 010).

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


class SmoothedAxis:
    """Um eixo da mão (0..1, ou None sem mão) suavizado e seguro.

    Estados (data-model.md do 005): Seguindo -> (sem mão) Segurando por HOLD_S ->
    Voltando para `neutral` em RETURN_S -> Neutro. Quando a mão volta, o filtro
    recomeça do valor atual, sem salto. Serve para a altura (velocidade) e para
    a posição horizontal (timbre).
    """

    HOLD_S = 0.5
    RETURN_S = 2.0
    # Limite de variação (SAFE-002), independente do filtro: o One Euro quase
    # não suaviza movimentos rápidos; aqui o valor anda no máximo MAX_RATE por
    # segundo (o quadro inteiro em ~0,33 s). A rampa do core suaviza por cima.
    MAX_RATE = 3.0

    def __init__(self, neutral: float = 0.5, filt: OneEuroFilter | None = None):
        self.neutral = neutral
        self._filter = filt or OneEuroFilter()
        self._v = neutral
        self._v_lost = neutral  # valor quando a mão sumiu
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
                start_t = self._last_t if self._last_t is not None else t
                self._filter.reset(self._v, start_t)
            target = _clip01(self._filter(t, _clip01(v)))
            self._v = self._limit_rate(t, target)
            self._visible = True
            self._last_seen = t
        else:
            if self._visible:
                self._v_lost = self._v
            self._visible = False
            if self._last_seen is not None:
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


class HandSpeedController:
    """Altura da mão (ou None) + instante -> velocidade a pedir (005)."""

    HOLD_S = SmoothedAxis.HOLD_S
    RETURN_S = SmoothedAxis.RETURN_S
    NEUTRAL = 0.5
    MAX_RATE = SmoothedAxis.MAX_RATE

    def __init__(self, filt: OneEuroFilter | None = None):
        self._axis = SmoothedAxis(self.NEUTRAL, filt)

    @property
    def height(self) -> float:
        return self._axis.value

    @property
    def hand_visible(self) -> bool:
        return self._axis.visible

    def update(self, t: float, h: float | None) -> float:
        return height_to_speed(self._axis.update(t, h))


# --- Timbre (spec 006) -------------------------------------------------------


def palm_x(landmarks, mirrored: bool) -> float:
    """Posição horizontal da palma, 0 = esquerda, 1 = direita, como a pessoa vê.

    Câmera: a janela mostra a imagem espelhada, então usa 1 - x.
    """
    x, _ = palm_center(landmarks)
    return 1.0 - x if mirrored else x


def x_to_tone(x: float) -> float:
    """0,15 -> -1 (abafado); 0,5 -> 0 (original); 0,85 -> +1 (brilhante)."""
    if math.isnan(x):
        return 0.0
    return 2.0 * _clip01((x - MARGIN) / (1.0 - 2 * MARGIN)) - 1.0


class HandToneController:
    """Posição horizontal (0..1, ou None) + instante -> timbre a pedir (-1..1).

    Mesma suavização, limite de variação e volta ao neutro da altura: sem mão,
    timbre e velocidade voltam juntos ao normal (TIM-003).
    """

    NEUTRAL = 0.5

    def __init__(self, filt: OneEuroFilter | None = None):
        self._axis = SmoothedAxis(self.NEUTRAL, filt)

    @property
    def x(self) -> float:
        return self._axis.value

    def update(self, t: float, x: float | None) -> float:
        return x_to_tone(self._axis.update(t, x))


# --- Tom pela pinça (spec 007) ------------------------------------------------

# Abertura da pinça (distância das pontas ÷ tamanho da palma) que vira 0 e 1 no
# eixo. Chute inicial; calibrar ao vivo (T034).
PINCH_CLOSED = 0.15
PINCH_OPEN = 1.05
# Faixa do tom em semitons (D-44: ±12, razão 0,5..2,0).
PITCH_SEMITONES = 12.0
# Zona morta em volta do original: |semitons| < 1 vira 0 (mão "neutra" não desafina).
PITCH_DEAD_ZONE = 1.0


def _dist(a, b) -> float:
    return math.hypot(a.x - b.x, a.y - b.y)


def pinch_openness(landmarks) -> float:
    """Abertura da pinça: |ponta do polegar - ponta do indicador| / |pulso - base do médio|.

    Dividir pelo tamanho da palma faz o valor não depender da distância à câmera.
    Palma de tamanho ~0 (landmarks degenerados) -> 0.
    """
    palm = _dist(landmarks[0], landmarks[9])
    if palm < 1e-6:
        return 0.0
    return _dist(landmarks[4], landmarks[8]) / palm


def openness_to_axis(o: float) -> float:
    """Abertura -> eixo 0..1 (PINCH_CLOSED -> 0, PINCH_OPEN -> 1)."""
    if math.isnan(o):
        return 0.5
    return _clip01((o - PINCH_CLOSED) / (PINCH_OPEN - PINCH_CLOSED))


def axis_to_pitch(v: float) -> float:
    """Eixo 0..1 -> tom: 0 -> 0,5 (-12 st); 0,5 -> 1,0; 1 -> 2,0 (+12 st).

    Linear em semitons, com zona morta de ±1 semitom em volta do original.
    """
    if math.isnan(v):
        return 1.0
    st = (2.0 * _clip01(v) - 1.0) * PITCH_SEMITONES
    if abs(st) < PITCH_DEAD_ZONE:
        st = 0.0
    return 2.0 ** (st / 12.0)


class HandPitchController:
    """Eixo da pinça (0..1, ou None sem mão) + instante -> tom a pedir (0,5..2,0).

    Mesma suavização, limite de variação e volta ao neutro dos outros eixos: sem
    mão, o tom volta ao original junto com velocidade e timbre (TIM-003).
    """

    NEUTRAL = 0.5

    def __init__(self, filt: OneEuroFilter | None = None):
        self._axis = SmoothedAxis(self.NEUTRAL, filt)

    @property
    def axis(self) -> float:
        return self._axis.value

    def update(self, t: float, v: float | None) -> float:
        return axis_to_pitch(self._axis.update(t, v))


# --- Reverb pela segunda mão (spec 008) ----------------------------------------


def _d2(a, b) -> float:
    return (a[0] - b[0]) ** 2 + (a[1] - b[1]) ** 2


class HandRoles:
    """Decide qual mão detectada é a principal e qual é a segunda, quadro a quadro.

    Papéis por continuidade: cada mão fica com o papel cuja última posição está
    mais perto (o rótulo esquerda/direita do MediaPipe inverte com o espelho e
    erra com a mão de lado). Regras (research do 008):
    - sem papel ativo, a primeira mão vira a principal;
    - a segunda só existe quando há principal;
    - a segunda nunca é promovida: se a principal some, a segunda continua segunda
      e uma mão nova vira a principal;
    - com os dois papéis ocupados, uma terceira mão é ignorada;
    - papel sem mão no quadro some (a suavização dos eixos cuida da volta).
    """

    def __init__(self):
        self.main: tuple[float, float] | None = None
        self.second: tuple[float, float] | None = None

    def update(self, centers) -> tuple[int | None, int | None]:
        """centers: centros das palmas detectadas. Devolve (índice da principal,
        índice da segunda), cada um ou None."""
        centers = list(centers)
        main_i = second_i = None
        free = list(range(len(centers)))

        if self.main is not None and self.second is not None and len(centers) >= 2:
            # Os dois papéis e pelo menos duas mãos: o par de menor distância total.
            best = None
            for i in free:
                for j in free:
                    if i == j:
                        continue
                    cost = _d2(centers[i], self.main) + _d2(centers[j], self.second)
                    if best is None or cost < best[0]:
                        best = (cost, i, j)
            _, main_i, second_i = best
        else:
            if self.main is not None and self.second is not None:
                # Uma mão só: fica com o papel mais perto; o outro some.
                i = free[0] if free else None
                if i is not None:
                    if _d2(centers[i], self.main) <= _d2(centers[i], self.second):
                        main_i = i
                    else:
                        second_i = i
            elif self.main is not None:
                if free:
                    main_i = min(free, key=lambda i: _d2(centers[i], self.main))
            elif self.second is not None:
                if free:
                    second_i = min(free, key=lambda i: _d2(centers[i], self.second))
            rest = [i for i in free if i not in (main_i, second_i)]
            if main_i is None and rest:
                main_i = rest.pop(0)
            if second_i is None and main_i is not None and rest and self.second is None:
                second_i = rest.pop(0)

        self.main = centers[main_i] if main_i is not None else None
        self.second = centers[second_i] if second_i is not None else None
        return main_i, second_i


def height_to_reverb(h: float) -> float:
    """Altura (0 embaixo .. 1 em cima, já com margem) -> reverb 0..1. NaN -> 0."""
    if math.isnan(h):
        return 0.0
    return _clip01(h)


class HandReverbController:
    """Altura da segunda mão (0..1, ou None sem segunda mão) + instante -> reverb.

    Mesma suavização, limite de variação e espera dos outros eixos, mas o neutro
    é 0: sem segunda mão, o reverb volta a 0 (D-45).
    """

    NEUTRAL = 0.0

    def __init__(self, filt: OneEuroFilter | None = None):
        self._axis = SmoothedAxis(self.NEUTRAL, filt)

    @property
    def height(self) -> float:
        return self._axis.value

    @property
    def visible(self) -> bool:
        return self._axis.visible

    def update(self, t: float, h: float | None) -> float:
        return height_to_reverb(self._axis.update(t, h))


# --- Compressão por tecla (spec 009) -------------------------------------------

#: Valor da compressão quando a tecla liga (D-46).
COMPRESSION_ON = 0.7


def toggle_compression(current: float) -> float:
    """Tecla c: desligada -> COMPRESSION_ON; qualquer valor > 0 -> 0."""
    return 0.0 if current > 0.0 else COMPRESSION_ON


# --- Humores por tecla (spec 010) -----------------------------------------------

#: Nome do estado neutro da demo (sem valores: o som da abertura).
MOOD_NEUTRAL = "neutro"

#: Humores da demo (D-47), moderados (AUD-006). Viram moodulator.mood.MoodState.
#: Os gestos continuam agindo em cima, como ajustes (velocidade e tom
#: multiplicam; timbre, reverb e compressão somam).
MOOD_STATES = {
    "calmo": {"speed": 0.85, "tone": -0.3, "reverb": 0.5},
    "alegre": {"speed": 1.1, "pitch": 2 ** (2 / 12), "tone": 0.2},
    "agitado": {"speed": 1.25, "tone": 0.4, "compression": 0.7},
}

#: Tecla -> humor forçado; a tecla 0 volta ao neutro e ao modo automático.
MOOD_KEYS = {"1": "calmo", "2": "alegre", "3": "agitado"}
MOOD_AUTO_KEY = "0"
