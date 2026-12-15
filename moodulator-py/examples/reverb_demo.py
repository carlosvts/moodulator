"""Equivalente em Python do examples/reverb_sweep.rs (spec 008).

Uso: python moodulator-py/examples/reverb_demo.py <arquivo>

Ouve o reverb sem câmera: varre 0 -> 1 -> 0 a 30 Hz, pausa e seek com a
cauda, pedidos fora da faixa e o fim da música com a cauda soando até sumir.
No fim imprime o pior tempo de uma chamada (SC-006: <= 1 ms).
"""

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
        f"   {s.state!r:24} {s.position:6.1f}s | reverb {s.reverb:.2f}"
        f" (alvo {s.reverb_target:.2f}) | clamps {s.reverb_clamps}",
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
        sys.exit("uso: reverb_demo.py <arquivo>")
    player = md.Player.open_with(sys.argv[1], md.PlayerOptions(max_volume=0.8))
    try:
        player.play()
        print("== seco (reverb 0)")
        watch(player, 3)
        print("== reverb 0 -> 1")
        sweep(player, 6, lambda x: x, player.set_reverb)
        watch(player, 3)
        print("== reverb 1 -> 0")
        sweep(player, 4, lambda x: 1 - x, player.set_reverb)

        print("== reverb 1, pausa de 2 s e retomada (a cauda continua)")
        timed(player.set_reverb, 1.0)
        watch(player, 3)
        player.pause()
        watch(player, 2)
        player.play()
        watch(player, 3)

        print("== seek para 30 s (trecho novo sem a cauda antiga)")
        timed(player.seek, 30.0)
        watch(player, 3)

        print("== 100x set_reverb(5.0) e set_reverb(nan): um aviso só")
        for _ in range(100):
            timed(player.set_reverb, 5.0)
            timed(player.set_reverb, float("nan"))
        watch(player, 1)

        end = player.status().duration - 4
        print(f"== fim da música com reverb 1 (seek para {end:.0f} s): a cauda soa até sumir")
        timed(player.seek, end)
        t0 = time.monotonic()
        player.wait(15)
        show(player)
        print(f"   terminou {time.monotonic() - t0:.1f} s depois do seek")
    finally:
        if not player.status().state.is_terminal():
            player.stop()
    print(f"pior chamada: {worst_ns / 1e6:.3f} ms (SC-006: <= 1 ms)")


if __name__ == "__main__":
    main()
