"""Lógica de controle da demo (D-50): a pose da mão vira uma estimativa de humor
para a máquina de estados (``moodulator.mood``, spec 010). Teclas forçam um
humor (1/2/3, 0 volta ao automático) e ligam a compressão (c, spec 009).

Antes (005–008) a altura, a pinça e a segunda mão mexiam em velocidade, tom e
reverb ao mesmo tempo; ao vivo isso confundia (D-49, D-50). Agora é uma mão e
um tipo de gesto: a pose. A máquina de estados cuida do resto (só troca com
estimativa firme, segura o humor por um tempo mínimo e faz a transição suave).

Tudo aqui é puro (sem câmera, sem áudio, sem relógio): recebe números e
rótulos e devolve números e rótulos. Por isso dá para testar com pytest.
"""

from __future__ import annotations

import math

# Landmarks do MediaPipe que formam a palma: pulso e a base de três dedos.
PALM_POINTS = (0, 5, 9, 17)


def palm_center(landmarks) -> tuple[float, float]:
    """Centro da palma em coordenadas normalizadas (x, y), y crescendo para baixo."""
    xs = [landmarks[i].x for i in PALM_POINTS]
    ys = [landmarks[i].y for i in PALM_POINTS]
    return sum(xs) / len(xs), sum(ys) / len(ys)


# --- Humores (spec 010) --------------------------------------------------------

#: Nome do estado neutro da demo (sem valores: o som da abertura).
MOOD_NEUTRAL = "neutro"

#: Humores da demo (D-47), moderados (AUD-006). Viram moodulator.mood.MoodState.
MOOD_STATES = {
    "calmo": {"speed": 0.85, "tone": -0.3, "reverb": 0.5},
    "alegre": {"speed": 1.1, "pitch": 2 ** (2 / 12), "tone": 0.2},
    "agitado": {"speed": 1.25, "tone": 0.4, "compression": 0.7},
}

#: Tecla -> humor forçado; a tecla 0 volta ao neutro e ao modo automático.
MOOD_KEYS = {"1": "calmo", "2": "alegre", "3": "agitado"}
MOOD_AUTO_KEY = "0"


# --- Pose da mão -> estimativa de humor (D-50) --------------------------------

#: Gesto do reconhecedor do MediaPipe -> humor. Poses fáceis e bem distintas
#: para o modelo. A palma aberta pede o neutro de forma explícita; sem mão,
#: a máquina volta sozinha ao neutro depois de 2 s sem estimativas.
POSE_MOODS = {
    "Closed_Fist": "calmo",
    "Thumb_Up": "alegre",
    "Victory": "agitado",
    "Open_Palm": MOOD_NEUTRAL,
}

#: Nome curto de cada pose para a janela (em inglês, como o resto da janela).
POSE_NAMES = {
    "Closed_Fist": "fist",
    "Thumb_Up": "thumb up",
    "Victory": "peace",
    "Open_Palm": "open palm",
}


def pose_estimate(gesture: str | None, score: float | None) -> tuple[str, float] | None:
    """Gesto + confiança do reconhecedor -> (humor, confiança 0..1), ou None.

    None quando não há mão, o gesto não está no mapa (ex.: "None",
    "Pointing_Up") ou a confiança é inválida. A estimativa é uma hipótese com
    confiança, não um fato: quem decide trocar é a máquina de estados.
    """
    if gesture is None or score is None:
        return None
    mood = POSE_MOODS.get(gesture)
    if mood is None:
        return None
    s = float(score)
    if not math.isfinite(s):
        return None
    return mood, min(1.0, max(0.0, s))


def pose_legend() -> str:
    """Linha de ajuda da janela: pose -> humor."""
    return "  ".join(f"{POSE_NAMES[g]}: {m}" for g, m in POSE_MOODS.items())


# --- Compressão por tecla (spec 009) -------------------------------------------

#: Valor da compressão quando a tecla liga (D-46).
COMPRESSION_ON = 0.7


def toggle_compression(current: float) -> float:
    """Tecla c: desligada -> COMPRESSION_ON; qualquer valor > 0 -> 0."""
    return 0.0 if current > 0.0 else COMPRESSION_ON
