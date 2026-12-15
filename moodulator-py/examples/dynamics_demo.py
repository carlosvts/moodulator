"""Equivalente em Python do examples/dynamics_sweep.rs (spec 009).

Uso: python moodulator-py/examples/dynamics_demo.py <arquivo>

Ouve o limitador (volume 2) e a compressão sem câmera: varre 0 -> 1 -> 0 a
30 Hz, pausa e seek, pedidos fora da faixa. No fim imprime o pior tempo de
uma chamada (SC-007: <= 1 ms).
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
        f"   {s.state!r:24} {s.position:6.1f}s | vol {s.volume:.2f}"
        f" | compressão {s.compression:.2f} (alvo {s.compression_target:.2f},"
        f" GR {s.compression_reduction_db:4.1f} dB) | limiter {s.limiter_reduction_db:4.1f} dB"
        f" | clamps {s.compression_clamps}",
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
        sys.exit("uso: dynamics_demo.py <arquivo>")
    print("ATENÇÃO: toca com volume 2 (o limitador segura no máximo digital).")
    print("Baixe o volume do sistema antes. Começa em 3 s...", flush=True)
    time.sleep(3)
    player = md.Player.open_with(sys.argv[1], md.PlayerOptions(max_volume=2.0))
    try:
        player.play()
        print("== volume 1, sem compressão")
        watch(player, 3)
        print("== volume 2: limitador agindo")
        timed(player.set_volume, 2.0)
        watch(player, 5)
        timed(player.set_volume, 1.0)
        print("== compressão 0 -> 1")
        sweep(player, 6, lambda x: x, player.set_compression)
        watch(player, 3)
        print("== compressão 1 -> 0")
        sweep(player, 4, lambda x: 1 - x, player.set_compression)

        print("== compressão 1, pausa de 2 s e retomada")
        timed(player.set_compression, 1.0)
        watch(player, 3)
        player.pause()
        watch(player, 2)
        player.play()
        watch(player, 2)

        print("== seek para 30 s")
        timed(player.seek, 30.0)
        watch(player, 3)

        print("== 100x set_compression(5.0) e set_compression(nan): um aviso só")
        for _ in range(100):
            timed(player.set_compression, 5.0)
            timed(player.set_compression, float("nan"))
        watch(player, 1)
    finally:
        if not player.status().state.is_terminal():
            player.stop()
    print(f"pior chamada: {worst_ns / 1e6:.3f} ms (SC-007: <= 1 ms)")


if __name__ == "__main__":
    main()
