"""Máquina de estados de humor sem câmera (spec 010).

Uso: python moodulator-py/examples/mood_demo.py <arquivo>

Um "detector" simulado manda estimativas a 30 quadros/s, com ruído de semente
fixa (sempre o mesmo roteiro). Ouça e leia as trocas impressas:

  0-5 s    sem estimativas                     -> fica no neutro
  5-15 s   "alegre" ruidoso em volta de 0,5    -> nenhuma troca (histerese)
  15-25 s  "agitado" firme em 0,8              -> troca em ~1 s
  25-33 s  "agitado" ruidoso entre 0,45 e 0,55 -> continua agitado
  33-38 s  sem estimativas                     -> volta ao neutro em ~2 s
  38-46 s  "calmo" firme em 0,75               -> troca em ~1 s
  46 s     go("alegre"): forçado, modo manual; "calmo" continua chegando e não muda nada
  52 s     release(): volta ao automático      -> "calmo" ainda firme: troca
"""

import random
import sys
import time

import moodulator as md
from moodulator.mood import MoodMachine, MoodState

# Os mesmos humores da demo da mão (demo/control.py).
STATES = [
    MoodState("calmo", speed=0.85, tone=-0.3, reverb=0.5),
    MoodState("alegre", speed=1.1, pitch=2 ** (2 / 12), tone=0.2),
    MoodState("agitado", speed=1.25, tone=0.4, compression=0.7),
]
FPS = 30
END = 60.0


def script(t, rng):
    """Estimativas do detector simulado no instante t (s)."""
    if 5 <= t < 15:
        return [("alegre", 0.5 + rng.uniform(-0.15, 0.15))]
    if 15 <= t < 25:
        return [("agitado", 0.8)]
    if 25 <= t < 33:
        return [("agitado", rng.uniform(0.45, 0.55))]
    if 38 <= t:
        return [("calmo", 0.75)]
    return []


def main():
    if len(sys.argv) < 2:
        sys.exit("uso: mood_demo.py <arquivo>")
    rng = random.Random(42)
    player = md.Player.open_with(sys.argv[1], md.PlayerOptions(max_volume=0.8, looping=True))
    player.set_volume(0.8)
    mood = MoodMachine(player, STATES, "neutro")
    worst = 0.0
    forced = released = False
    start = time.monotonic()
    next_print = 0.0
    try:
        player.play()
        while (t := time.monotonic() - start) < END:
            if t >= 46 and not forced:
                forced = True
                c = mood.go("alegre")
                print(f"{t:5.1f}s  go('alegre'): TROCA {c.previous} -> {c.current} ({c.reason.value})")
            if t >= 52 and not released:
                released = True
                mood.release()
                print(f"{t:5.1f}s  release()")
            t0 = time.perf_counter()
            for label, conf in script(t, rng):
                mood.observe(label, conf)
            change = mood.update()
            worst = max(worst, time.perf_counter() - t0)
            if change:
                print(f"{t:5.1f}s  TROCA {change.previous} -> {change.current} ({change.reason.value})")
            if t >= next_print:
                print(f"{t:5.1f}s  {mood.status()}", flush=True)
                next_print += 1.0
            time.sleep(1 / FPS)
    finally:
        player.stop()
    print(f"pior observe+update: {worst * 1e3:.3f} ms (SC-005: <= 1 ms)")


if __name__ == "__main__":
    main()
