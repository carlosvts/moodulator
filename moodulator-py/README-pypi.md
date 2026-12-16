# moodulator

Real-time music modulation for human-robot interaction (HRI), written in Rust with Python bindings.

A robot, or a computer-vision loop with OpenCV, changes the music while it plays: speed/BPM, pitch, tone, reverb and compression. Changes ramp smoothly and never clip.

- **Time-stretch**: speed 0.25× to 4× without changing the pitch, or set a target BPM.
- **Automatic BPM detection**: if you don't pass the original BPM, it is estimated when the file opens, with a confidence value. Without a clear pulse it stays unknown and is never guessed.
- **Pitch shift** (±12 semitones), **tone** filter, **reverb**, **compression**, and an always-on **peak limiter**.
- **Mood state machine** (`moodulator.mood`): smooth transitions between moods driven by your detector's estimates.
- Safe by default: out-of-range values are clamped, there is a volume ceiling, and the player reports `DeviceLost` if the audio device disappears.

## Install

Requirements:
- Linux on x86_64 or aarch64;
- Python 3.10 or newer;
- the system ALSA library (`sudo apt install libasound2` on Debian/Ubuntu, `sudo dnf install alsa-lib` on Fedora).

No Rust toolchain is needed.

```sh
pip install moodulator
```

## Example

```python
import moodulator

player = moodulator.Player.open("song.mp3")   # BPM is estimated while opening
s = player.status()
print(s.bpm, s.bpm_source, s.bpm_confidence)  # e.g. 108.1 BpmSource.Detected 0.44

player.play()
player.set_bpm(120)        # works when the BPM is known (given or detected)
player.set_pitch(2 ** (3 / 12))  # +3 semitones
player.set_reverb(0.4)
player.wait(10)
player.stop()
```

If the detection picks half or double the real tempo, pass the right value:

```python
player = moodulator.Player.open_with(
    "song.mp3", moodulator.PlayerOptions(bpm=140)
)
```

## Links

- Source code, hand-tracking demo and documentation: https://github.com/carlosvts/moodulator
- Issues: https://github.com/carlosvts/moodulator/issues

## License

MIT © 2026 Carlos Vinícius. You may use, modify and redistribute the code, as long as you keep the copyright notice and the license text. See https://github.com/carlosvts/moodulator/blob/main/LICENSE.
