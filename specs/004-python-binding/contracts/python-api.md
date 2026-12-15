# Contrato: API Python (004-python-binding)

Espelho 1:1 do contrato Rust ([002](../../002-control-api/contracts/rust-api.md) + [003](../../003-enhancing/contracts/rust-api.md)), D-36. Comportamento, faixas, limites e avisos são os do core; o binding não reimplementa regras. Este arquivo é a fonte do `moodulator.pyi`.

```python
# import moodulator
from typing import Optional

class PlaybackState:                       # enum; compare com ==
    Playing: "PlaybackState"
    Paused: "PlaybackState"
    Stopped: "PlaybackState"
    Finished: "PlaybackState"
    DeviceLost: "PlaybackState"
    def is_terminal(self) -> bool: ...     # Stopped, Finished, DeviceLost

class PlayerOptions:
    max_volume: float                      # 0.0..=4.0; padrão 1.0
    bpm: Optional[float]                   # BPM original; padrão None (habilita set_bpm)
    looping: bool                          # padrão False
    rewind_on_end: bool                    # padrão False (D-30)
    def __init__(self, *, max_volume: float = 1.0, bpm: Optional[float] = None,
                 looping: bool = False, rewind_on_end: bool = False) -> None: ...

class Status:                              # retrato imutável (D-20, D-25)
    state: PlaybackState
    position: float                        # s
    duration: float                        # s
    speed_target: float
    speed: float                           # efetiva (rampa)
    volume_target: float
    volume: float                          # efetivo (rampa)
    max_volume: float
    bpm: Optional[float]
    stream_errors: int
    buffer_frames: int
    latency_ms: Optional[float]
    speed_clamps: int
    volume_clamps: int
    seek_clamps: int

class Player:                              # sem construtor: use open/open_with
    @staticmethod
    def open(path: str) -> "Player": ...                                # FileError, FormatError, DeviceError
    @staticmethod
    def open_with(path: str, options: PlayerOptions) -> "Player": ...   # + InvalidOptionError

    # Transporte (voltam na hora)
    def play(self) -> None: ...
    def pause(self) -> None: ...
    def stop(self) -> None: ...
    def wait(self, timeout: Optional[float] = None) -> bool: ...
        # True se terminou (Stopped/Finished/DeviceLost). timeout em s; None = sem limite;
        # <= 0 = só consulta; NaN/inf = ValueError. Ctrl+C → KeyboardInterrupt (o player segue).

    # Parâmetros (voltam na hora; fora da faixa → limite + aviso único)
    def set_speed(self, speed: float) -> None: ...
    def set_bpm(self, bpm: float) -> None: ...      # BpmUnknownError sem bpm nas opções
    def set_volume(self, volume: float) -> None: ...
    def set_looping(self, looping: bool) -> None: ...
    def seek(self, seconds: float) -> None: ...

    # Telemetria
    def status(self) -> Status: ...

class MoodulatorError(Exception): ...
class FileError(MoodulatorError): ...          # FileNotFound
class FormatError(MoodulatorError): ...        # UnsupportedFormat, NoAudioTrack, Decode
class DeviceError(MoodulatorError): ...        # NoOutputDevice, UnsupportedDeviceConfig, Stream
class BpmUnknownError(MoodulatorError): ...    # BpmUnknown
class InvalidOptionError(MoodulatorError): ... # InvalidOption
```

Exemplo (US1):

```python
import time
import moodulator as md

player = md.Player.open_with("musics/i-wish-you-love.mp3", md.PlayerOptions(max_volume=0.8))
player.play()
while not player.status().state.is_terminal():
    player.set_speed(1.3)          # a lógica de "mood" é de quem chama (D-16)
    time.sleep(1 / 30)
```

Diferenças em relação ao Rust (só onde o Python obriga):

- `wait(timeout=None) -> bool` substitui `wait()` + `wait_timeout(Duration)` (D-31).
- `set_bpm` lança `BpmUnknownError` em vez de devolver `Result`.
- `Option<T>` → `Optional[T]`; `f32`/`f64` → `float` (inteiros aceitos); `u32`/`u64` → `int`.
- `PlaybackState::Playing` → `PlaybackState.Playing`.
