"""moodulator: modulação de áudio em tempo real para HRI.

O motor é escrito em Rust (módulo nativo ``moodulator._core``); este pacote
reexporta tudo dele, então ``import moodulator`` funciona como sempre. A
máquina de estados de humor fica em ``moodulator.mood`` (spec 010, D-47).
"""

try:
    from . import _core  # noqa: F401
except ImportError as e:
    # Sem a ALSA do sistema o erro seria só "libasound.so.2: cannot open shared
    # object file"; repetimos dizendo o que instalar (spec 011, FAIL-003).
    if "libasound" in str(e):
        raise ImportError(
            "o moodulator precisa da biblioteca de áudio ALSA do sistema "
            "(libasound.so.2): sudo apt install libasound2 (Ubuntu/Debian; "
            "libasound2t64 no 24.04+) ou sudo dnf install alsa-lib (Fedora)"
        ) from e
    raise

from ._core import (
    COMPRESSION_MAX,
    COMPRESSION_MIN,
    PITCH_MAX,
    PITCH_MIN,
    RESONANCE_MAX,
    RESONANCE_MIN,
    REVERB_MAX,
    REVERB_MIN,
    SPEED_MAX,
    SPEED_MIN,
    TONE_MAX,
    TONE_MIN,
    BpmSource,
    BpmUnknownError,
    DeviceError,
    FileError,
    FormatError,
    InvalidOptionError,
    MoodulatorError,
    PlaybackState,
    Player,
    PlayerOptions,
    Status,
)
from . import mood

__all__ = [
    "Player",
    "PlayerOptions",
    "Status",
    "PlaybackState",
    "BpmSource",
    "MoodulatorError",
    "FileError",
    "FormatError",
    "DeviceError",
    "BpmUnknownError",
    "InvalidOptionError",
    "SPEED_MIN",
    "SPEED_MAX",
    "TONE_MIN",
    "TONE_MAX",
    "RESONANCE_MIN",
    "RESONANCE_MAX",
    "PITCH_MIN",
    "PITCH_MAX",
    "REVERB_MIN",
    "REVERB_MAX",
    "COMPRESSION_MIN",
    "COMPRESSION_MAX",
    "mood",
]
