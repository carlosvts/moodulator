"""Equivalente em Python do examples/pitch_sweep.rs (spec 007).

Uso: python moodulator-py/examples/pitch_demo.py <arquivo>

Ouve o pitch shift sem câmera: varre o tom 1 -> 2 -> 0.5 -> 1 a 30 Hz, depois
tom fixo com a velocidade mudando, o conflito (velocidade vence) e pedidos fora
da faixa. No fim imprime o pior tempo de uma chamada (SC-006: <= 1 ms).
"""

import math
import sys
import time

import moodulator as md

worst_ns = 0


def timed(fn, *args):
    """Chama fn(*args) medindo o tempo; guarda o pior caso."""
    global worst_ns
    t = time.perf_counter_ns()
    result = fn(*args)
    worst_ns = max(worst_ns, time.perf_counter_ns() - t)
    return result


def show(player):
    s = timed(player.status)
    st = 12 * math.log2(s.pitch)
    print(
        f"   {s.state!r:24} {s.position:6.1f}s | vel {s.speed:.2f}"
        f" | tom {s.pitch:.3f} ({st:+.1f} st, alvo {s.pitch_target:.3f}) | clamps {s.pitch_clamps}",
        flush=True,
    )


def sweep(player, seconds, value, send):
    """Manda value(x), x de 0 a 1, a 30 Hz por `seconds`; mostra o status a cada 0,5 s."""
    start = time.monotonic()
    next_show = 0.0
    while (t := time.monotonic() - start) < seconds:
        timed(send, value(t / seconds))
        if t >= next_show:
            show(player)
            next_show += 0.5
        time.sleep(1 / 30)


def watch(player, seconds):
    end = time.monotonic() + seconds
    while time.monotonic() < end:
        show(player)
        time.sleep(0.5)


def main():
    if len(sys.argv) < 2:
        sys.exit("uso: pitch_demo.py <arquivo>")
    player = md.Player.open_with(sys.argv[1], md.PlayerOptions(max_volume=0.8, looping=True))
    try:
        player.play()
        print("== original (tom 1.0)")
        watch(player, 3)
        print("== tom 1 -> 2 (uma oitava acima)")
        sweep(player, 4, lambda x: 1 + x, player.set_pitch)
        print("== tom 2 -> 0.5 (passa pelo original, termina uma oitava abaixo)")
        sweep(player, 6, lambda x: 2 - 1.5 * x, player.set_pitch)
        print("== tom 0.5 -> 1")
        sweep(player, 3, lambda x: 0.5 + 0.5 * x, player.set_pitch)

        print("== tom 1.5 (+7 st) fixo, velocidade 0.5 -> 2.0")
        timed(player.set_pitch, 1.5)
        sweep(player, 6, lambda x: 0.5 + 1.5 * x, player.set_speed)
        timed(player.set_speed, 1.0)

        print("== conflito: velocidade 0.25 com tom 2.0 (a velocidade vence)")
        timed(player.set_pitch, 2.0)
        timed(player.set_speed, 0.25)
        watch(player, 3)
        print("== velocidade volta a 1.0: o tom 2.0 volta")
        timed(player.set_speed, 1.0)
        watch(player, 2)

        print("== 100x set_pitch(9.0) e set_pitch(nan): um aviso só")
        for _ in range(100):
            timed(player.set_pitch, 9.0)
            timed(player.set_pitch, float("nan"))
        watch(player, 1.5)

        print("== set_pitch(1.0): volta ao original")
        timed(player.set_pitch, 1.0)
        watch(player, 2)
    finally:
        player.stop()
    print(f"pior chamada: {worst_ns / 1e6:.3f} ms (SC-006: <= 1 ms)")


if __name__ == "__main__":
    main()
