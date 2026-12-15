"""Equivalente em Python do examples/control_demo.rs (marco 4).

Uso: python moodulator-py/examples/control_demo.py <arquivo> [bpm_original]

Passa por todos os controles, imprime o retrato 2x/s e, no fim, o pior tempo
de uma chamada de controle feita do Python (SC-002: <= 1 ms).
"""

import sys
import time

import moodulator as md

worst_ns = 0


def timed(fn, *args):
    """Chama fn(*args) medindo o tempo; guarda o pior caso (TIM-003)."""
    global worst_ns
    t = time.perf_counter_ns()
    result = fn(*args)
    worst_ns = max(worst_ns, time.perf_counter_ns() - t)
    return result


def step(name):
    print(f"== {name}", flush=True)


def watch(player, seconds):
    for _ in range(int(seconds * 2)):
        time.sleep(0.5)
        s = timed(player.status)
        print(
            f"   {s.state!r:24} {s.position:6.1f}/{s.duration:.1f}s"
            f" | speed {s.speed_target:.2f}->{s.speed:.2f}"
            f" | vol {s.volume_target:.2f}->{s.volume:.2f} (max {s.max_volume:.1f})"
            f" | bpm {s.bpm} | clamps s{s.speed_clamps}/v{s.volume_clamps}/k{s.seek_clamps}"
            f" | lat {s.latency_ms if s.latency_ms is None else round(s.latency_ms, 1)} ms | err {s.stream_errors}",
            flush=True,
        )


def main():
    if len(sys.argv) < 2:
        sys.exit("usage: control_demo.py <file> [bpm]")
    path = sys.argv[1]
    bpm = float(sys.argv[2]) if len(sys.argv) > 2 else None

    player = md.Player.open_with(path, md.PlayerOptions(max_volume=0.8, bpm=bpm))

    step("play")
    timed(player.play)
    watch(player, 3)

    step("pause (2 s)")
    timed(player.pause)
    watch(player, 2)
    step("resume")
    timed(player.play)
    watch(player, 2)

    step("100x set_volume(2.0): expect ONE warning, volume stays at 0.8")
    for _ in range(100):
        timed(player.set_volume, 2.0)
    watch(player, 1)
    step("set_volume(0.3) (200 ms ramp)")
    timed(player.set_volume, 0.3)
    watch(player, 2)
    step("set_volume(0.8)")
    timed(player.set_volume, 0.8)

    step("seek(30.0)")
    timed(player.seek, 30.0)
    watch(player, 3)

    try:
        timed(player.set_bpm, 140.0)
        print("== set_bpm(140) ok")
    except md.BpmUnknownError as e:
        print(f"== set_bpm(140) -> BpmUnknownError: {e}")
    watch(player, 3)
    timed(player.set_speed, 1.0)

    step("loop on + seek to 4 s before the end: should wrap to the start")
    timed(player.set_looping, True)
    timed(player.seek, player.status().duration - 4.0)
    watch(player, 7)

    step("seek(99999): clamped, one warning")
    timed(player.seek, 99999.0)
    watch(player, 2)

    t = time.perf_counter()
    done = player.wait(1.0)
    print(f"== wait(1.0) while playing -> {done} after {(time.perf_counter() - t) * 1000:.0f} ms"
          " (expect False, ~1000)")

    step("stop")
    timed(player.stop)
    t = time.perf_counter()
    done = player.wait(1.0)
    print(f"== wait(1.0) after stop -> {done} after {(time.perf_counter() - t) * 1000:.0f} ms"
          " (expect True, fast)")
    step("set_speed after stop: ignored, one warning")
    timed(player.set_speed, 2.0)
    print(f"   {player.status()!r}")
    del player  # libera o dispositivo antes do próximo player

    player = md.Player.open_with(path, md.PlayerOptions(max_volume=0.8, rewind_on_end=True))
    step("rewind_on_end: seek to 2 s before the end + play")
    timed(player.seek, player.status().duration - 2.0)
    timed(player.play)
    watch(player, 3)
    print("== expect Paused at 0.0 above; play() again")
    timed(player.play)
    watch(player, 2)
    step("stop")
    timed(player.stop)
    player.wait()
    print(f"   {player.status()!r}")

    print(f"[INFO] worst API call from Python: {worst_ns / 1000:.1f} µs (SC-002: <= 1000)")


if __name__ == "__main__":
    main()
