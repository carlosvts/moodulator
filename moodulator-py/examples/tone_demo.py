"""Equivalente em Python do examples/tone_sweep.rs (spec 006).

Uso: python moodulator-py/examples/tone_demo.py <arquivo>

Ouve o filtro de timbre sem câmera: varre o timbre 0 -> -1 -> +1 -> 0 a 30 Hz,
depois a ressonância com timbre -0.5, um "wah" e pedidos fora da faixa.
No fim imprime o pior tempo de uma chamada (SC-005: <= 1 ms).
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
    print(
        f"   {s.state!r:24} {s.position:6.1f}s | tone {s.tone:+.2f} (alvo {s.tone_target:+.2f})"
        f" | Q {s.resonance:.2f} | clamps tone {s.tone_clamps} Q {s.resonance_clamps}",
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


def main():
    if len(sys.argv) < 2:
        sys.exit("uso: tone_demo.py <arquivo>")
    player = md.Player.open_with(sys.argv[1], md.PlayerOptions(max_volume=0.8, looping=True))
    rmin, rmax = 1 / math.sqrt(2), 4.0
    try:
        player.play()
        print("== original (tone 0)")
        sweep(player, 3, lambda x: 0.0, player.set_tone)
        print("== tone 0 -> -1 (abafado)")
        sweep(player, 3, lambda x: -x, player.set_tone)
        print("== tone -1 -> +1 (passa pelo original, termina fino)")
        sweep(player, 6, lambda x: -1 + 2 * x, player.set_tone)
        print("== tone +1 -> 0")
        sweep(player, 3, lambda x: 1 - x, player.set_tone)

        print("== tone -0.5, ressonância mínima -> 4")
        player.set_tone(-0.5)
        sweep(player, 4, lambda x: rmin + (rmax - rmin) * x, player.set_resonance)
        print('== "wah": tone -0.9 <-> -0.2 com ressonância 4')
        sweep(player, 6, lambda x: -0.55 - 0.35 * math.cos(x * 6 * math.pi), player.set_tone)
        sweep(player, 2, lambda x: rmax - (rmax - rmin) * x, player.set_resonance)

        print("== 100x set_tone(5.0) e set_resonance(nan): um aviso de cada")
        for _ in range(100):
            timed(player.set_tone, 5.0)
            timed(player.set_resonance, float("nan"))
        time.sleep(1)
        show(player)

        print("== set_tone(0): volta ao original")
        timed(player.set_tone, 0.0)
        time.sleep(1)
        show(player)
    finally:
        player.stop()
    print(f"pior chamada: {worst_ns / 1e6:.3f} ms (SC-005: <= 1 ms)")


if __name__ == "__main__":
    main()
