"""Fixtures dos testes do binding (004).

Testes que precisam de saída de áudio usam a fixture `player`, que pula o teste
se não houver dispositivo (DeviceError) ou se a música de teste não existir.
"""

from pathlib import Path

import pytest

import moodulator as md

REPO = Path(__file__).resolve().parents[2]
MUSIC = REPO / "musics" / "i-wish-you-love.mp3"


def open_or_skip(**options):
    if not MUSIC.exists():
        pytest.skip(f"música de teste ausente: {MUSIC}")
    try:
        return md.Player.open_with(str(MUSIC), md.PlayerOptions(**options))
    except md.DeviceError as e:
        pytest.skip(f"sem dispositivo de áudio: {e}")


@pytest.fixture
def player():
    p = open_or_skip(max_volume=0.8)
    yield p
    p.stop()
