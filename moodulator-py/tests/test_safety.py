"""HRI: limites do core valem pelo Python (SAFE-001) e sair do script para o som (SAFE-002)."""

import math
import subprocess
import sys
import time

import pytest

from conftest import MUSIC


def test_extreme_values_stay_in_range(player):
    player.play()
    player.set_volume(100)
    player.set_speed(1e9)
    s = player.status()
    assert s.volume_target <= s.max_volume == pytest.approx(0.8)
    assert s.speed_target <= 4.0
    player.set_speed(1e-9)
    assert player.status().speed_target >= 0.25
    player.set_speed(float("nan"))  # inválido: ignorado com aviso
    assert not math.isnan(player.status().speed_target)
    player.seek(-5)
    s = player.status()
    assert s.position >= 0
    assert s.volume_clamps >= 1 and s.speed_clamps >= 1 and s.seek_clamps >= 1


def test_exit_while_playing_stops_sound():
    if not MUSIC.exists():
        pytest.skip("música de teste ausente")
    code = (
        "import sys, time, moodulator as md\n"
        "try:\n"
        f"    p = md.Player.open({str(MUSIC)!r})\n"
        "except md.DeviceError:\n"
        "    sys.exit(77)\n"
        "p.play(); time.sleep(0.5)\n"
        "print('exiting', flush=True)\n"
    )
    t = time.perf_counter()
    r = subprocess.run([sys.executable, "-c", code], capture_output=True, text=True, timeout=30)
    if r.returncode == 77:
        pytest.skip("sem dispositivo de áudio")
    assert r.returncode == 0, r.stderr
    assert "exiting" in r.stdout
    # abrir (decodificar) + 0,5 s tocando + saída; a saída em si deve ser rápida
    assert time.perf_counter() - t <= 15
