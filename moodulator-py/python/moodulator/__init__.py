"""moodulator: modulação de áudio em tempo real para HRI.

O motor é escrito em Rust (módulo nativo ``moodulator._core``); este pacote
reexporta tudo dele, então ``import moodulator`` funciona como sempre. A
máquina de estados de humor fica em ``moodulator.mood`` (spec 010, D-47).
"""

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
