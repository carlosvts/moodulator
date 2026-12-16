<p align="center">
  <img src="assets/banner.svg" alt="moodulator: pixel-art cow mascot next to the moodulator wordmark" width="640">
</p>

<p align="center">
  <b>Real-time audio modulation in Rust, with Python bindings.</b><br>
  Built for human-robot interaction: let a camera, a gesture or a robot change the music while it plays.
</p>

<p align="center">
  <a href="https://github.com/carlosvts/moodulator/actions/workflows/ci.yml"><img src="https://github.com/carlosvts/moodulator/actions/workflows/ci.yml/badge.svg" alt="CI"></a>
</p>

---

**moodulator** (*mood* + *modulate*) plays an audio file and lets you change its **speed without changing its pitch**, its volume and its position, live, from Rust or Python. Every control call returns immediately (well under a millisecond) and the change is applied with a smooth ramp, so you can call it from a computer-vision loop on every frame.

The core does audio only. Deciding *what* to do (reacting to a face, a hand, a robot state) lives in your Python code, on top of the library.

<!-- GIF of the hand demo goes here: assets/demo.gif -->

## Features

- **Time-stretch in real time** (WSOLA): speed 0.25× to 4×, same pitch; or set a target BPM.
- **Automatic BPM detection**: when you don't pass the original BPM, the library estimates it while opening the file (one global tempo, 60–200 BPM, with a confidence 0..1), so `set_bpm` just works. It never guesses: without a clear pulse (speech, ambient sound) the BPM stays unknown and you get one warning. It may pick half or double the real tempo (it prefers values near 120); pass `bpm` to override. `status()` shows `bpm_source` (`Given`/`Detected`/`Unknown`) and `bpm_confidence`.
- **Tone filter** in real time: one `tone` knob from -1 (muffled, low-pass) through 0 (original) to +1 (thin/bright, high-pass), plus resonance for a "wah" sound. Gain is compensated, so it never goes above the volume ceiling.
- **Pitch shift** in real time: pitch ratio 0.5 to 2.0 (±12 semitones) without changing the speed; works together with time-stretch (if the two can't both be met, speed wins). Own windowed-sinc resampler with anti-aliasing; pitch 1.0 is bit-for-bit the original.
- **Reverb** in real time: one knob from 0 (dry, bit-for-bit original) to 1 (big hall, ~3.5 s tail). Own 8-line feedback delay network; level-compensated and never above the volume ceiling. Pause freezes the tail, seek clears it, and at the end of the song the tail rings out.
- **Always-on peak limiter**: the output never goes above `min(1, max_volume)`, with no clipping distortion (2 ms look-ahead). Below the ceiling it changes nothing.
- **Compression** with one knob from 0 (off, bit-for-bit original) to 1 (quiet and loud parts much closer), level-compensated.
- **Mood state machine** (Python, `moodulator.mood`): your detector reports labels with a confidence (`observe("happy", 0.8)`); the machine switches mood only on firm estimates (hysteresis, minimum time per mood, back to neutral when estimates stop) and glides all parameters over 2 s. Your own controls (e.g. gestures) adjust on top of the mood.
- **Control API**: play, pause, stop, seek, loop, volume, speed, BPM, tone, resonance, pitch, reverb, wait with timeout, and a status snapshot (state, position, speed, latency, clamps).
- **Safe by default**: out-of-range values are clamped (with a single warning), a volume ceiling is set when opening, and changes ramp instead of jumping.
- **Resilient**: if the audio device disappears (e.g. Bluetooth headphones turned off) the player reports `DeviceLost` instead of hanging.
- **Python bindings** (PyO3 + maturin): `import moodulator`, same API as Rust, with typed exceptions and stubs for autocompletion.
- **Hand demo**: raise or lower your hand to change the parameter picked on the keyboard (speed, pitch, tone or reverb); keys 1/2/3 apply a mood on top (OpenCV + MediaPipe, see [`demo/`](demo/)).

Linux only for now (x86_64 and aarch64), via ALSA/PulseAudio/PipeWire.

## Quick start (Python)

**Install** (Linux x86_64 or aarch64, Python ≥ 3.10, no Rust needed):

```sh
sudo apt install libasound2        # system ALSA library (Fedora: sudo dnf install alsa-lib)
pip install moodulator
```

The same wheels are attached to each [GitHub Release](https://github.com/carlosvts/moodulator/releases). Step by step (in Portuguese): [`moodulator-py/README.md`](moodulator-py/README.md#instalar).

**From source**, you need Rust, Python ≥ 3.10 and the ALSA headers (`libasound2-dev` on Ubuntu/Debian, `alsa-lib-devel` on Fedora).

```sh
git clone --recursive https://github.com/carlosvts/moodulator.git && cd moodulator
python3 -m venv .venv && . .venv/bin/activate
pip install "maturin>=1.16,<2"
maturin develop --release -m moodulator-py/Cargo.toml
```

```python
import time
import moodulator as md

player = md.Player.open_with("song.mp3", md.PlayerOptions(max_volume=0.8))
player.play()
time.sleep(3)
player.set_speed(1.5)      # 50% faster, same pitch
time.sleep(3)
player.set_speed(0.75)     # slower
player.set_tone(-0.6)      # muffled (low-pass); +0.6 = bright; 0 = original
player.set_resonance(3.0)  # "wah" near the cutoff, 0.707..4
player.set_pitch(1.5)      # +7 semitones, same speed; 2 ** (st / 12)
player.set_reverb(0.6)     # room ambience: 0 = dry, 1 = big hall
player.set_compression(0.7)  # denser sound: 0 = off, 1 = heavily compressed
player.wait(5.0)           # wait up to 5 s (Ctrl+C works)
player.stop()
```

Mood state machine: the detector is yours; the machine decides when the mood really changed and glides the sound.

```python
from moodulator.mood import MoodMachine, MoodState

mood = MoodMachine(player, [
    MoodState("calm", speed=0.85, reverb=0.5),
    MoodState("excited", speed=1.25, compression=0.7),
])
while True:                       # once per camera frame
    for label, conf in detector():
        mood.observe(label, conf)  # estimates, not facts about the person
    if change := mood.update():
        print(change)              # e.g. neutral -> excited (estimate, t=...)
```

More in [`moodulator-py/README.md`](moodulator-py/README.md) (in Portuguese).

## Quick start (Rust)

```rust
use moodulator::player::{Player, PlayerOptions};
use std::{thread::sleep, time::Duration};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let player = Player::open_with("song.mp3", PlayerOptions { max_volume: 0.8, ..Default::default() })?;
    player.play();
    sleep(Duration::from_secs(3));
    player.set_speed(1.5);
    player.wait_timeout(Duration::from_secs(5));
    player.stop();
    Ok(())
}
```

Examples: `cargo run --release --example control_demo song.mp3` (also `play_file`, `play_speed`, `speed_sweep`, `tone_sweep`, `pitch_sweep`, `reverb_sweep`, `dynamics_sweep`). Python: `moodulator-py/examples/` (`mood_demo.py` plays a scripted, noisy detector).

## Hand demo

```sh
pip install -r demo/requirements.txt
bash demo/get_model.sh
python demo/hand_speed.py --music song.mp3 --timing
```

Keys pick what your hand controls: **v** speed (bottom 0.5×, middle 1×, top 2×), **p** pitch (−12 to +12 semitones), **t** tone (muffled to bright), **r** reverb (dry to big hall). Switching keeps the previous value, so effects stack; **x** resets everything. With no hand, the selected parameter glides back to the original in about 2.5 s. Keys 1/2/3 apply a mood (calm, happy, agitated) through the mood state machine, and the hand adjusts on top. Nothing is recorded or sent anywhere. Details in [`demo/README.md`](demo/README.md).

## Audio files

No music ships with the repository. Use your own files (MP3, WAV, FLAC, OGG…); the examples and docs assume something like `musics/song.mp3` (the `musics/` folder is git-ignored). Python tests that need audio are skipped when `musics/i-wish-you-love.mp3` is missing.

## Project layout

| Path | What |
|---|---|
| `src/` | Rust core: decoder, WSOLA time-stretch, tone filter (SVF), pitch resampler (windowed sinc), reverb (FDN), compressor, peak limiter, player and audio thread |
| `examples/` | Rust examples |
| `moodulator-py/` | Python bindings (PyO3), stubs, tests, Python example |
| `demo/` | Hand-height → speed demo (OpenCV + MediaPipe) |
| `assets/` | Logo, wordmark and mascot (SVG) |
| `docs/` | Vision, decisions, architecture, milestones (Portuguese) |
| `specs/` | Spec-driven development artifacts per milestone (HRI spec kit) |

## Status

Milestones 1–5 are done: playback, real-time time-stretch, control API, Python bindings and the webcam demo. Milestone 6 (this README, visuals, repo cleanup) is in progress. After it come the extra features: tone filter (`specs/006-tone-filter`), pitch shift (`specs/007-pitch-shift`), reverb (`specs/008-reverb`), limiter/compressor (`specs/009-limiter-compressor`) and the mood state machine (`specs/010-mood-state-machine`). More ideas are listed in [`docs/escopo_mvp.md`](docs/escopo_mvp.md). See [`docs/marcos.md`](docs/marcos.md).

## Development

```sh
cargo fmt --all --check && cargo clippy --all-targets && cargo test
pytest moodulator-py/tests demo/tests
```

CI runs the same checks on every push to `main` and on every pull request; a `vX.Y.Z` tag builds and verifies the Linux wheels, publishes a GitHub Release and uploads the same wheels to [PyPI](https://pypi.org/project/moodulator/). How to cut a release: [`docs/lancamento.md`](docs/lancamento.md).

Built with [cpal](https://github.com/RustAudio/cpal), [symphonia](https://github.com/pdeljanov/Symphonia), [PyO3](https://pyo3.rs) and [maturin](https://www.maturin.rs). Logo font: [Fredoka](https://github.com/hafontia/Fredoka-One) (SIL OFL 1.1), converted to outlines.

## License

MIT © 2026 Carlos Vinícius. You may use, modify and redistribute moodulator, including in other projects, as long as you keep the copyright notice and the license text. See [`LICENSE`](LICENSE).
