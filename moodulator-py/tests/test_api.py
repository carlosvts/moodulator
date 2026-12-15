"""SC-006: os nomes do contrato existem no módulo e no moodulator.pyi."""

import ast
from pathlib import Path

import moodulator as md

PYI = Path(__file__).resolve().parents[1] / "moodulator.pyi"

CONTRACT = {
    "PlaybackState": ["Playing", "Paused", "Stopped", "Finished", "DeviceLost", "is_terminal"],
    "PlayerOptions": ["max_volume", "bpm", "looping", "rewind_on_end", "tone", "resonance", "pitch", "reverb", "compression"],
    "Status": [
        "state", "position", "duration", "speed_target", "speed", "volume_target", "volume",
        "max_volume", "bpm", "stream_errors", "buffer_frames", "latency_ms",
        "speed_clamps", "volume_clamps", "seek_clamps",
        "tone_target", "tone", "resonance", "tone_clamps", "resonance_clamps",
        "pitch_target", "pitch", "pitch_clamps",
        "reverb_target", "reverb", "reverb_clamps",
        "compression_target", "compression", "compression_clamps",
        "compression_reduction_db", "limiter_reduction_db",
    ],
    "Player": [
        "open", "open_with", "play", "pause", "stop", "wait",
        "set_speed", "set_bpm", "set_volume", "set_tone", "set_resonance", "set_pitch", "set_reverb", "set_compression", "set_looping",
        "seek", "status",
    ],
    "MoodulatorError": [],
    "FileError": [],
    "FormatError": [],
    "DeviceError": [],
    "BpmUnknownError": [],
    "InvalidOptionError": [],
}


def pyi_names():
    tree = ast.parse(PYI.read_text(encoding="utf-8"))
    names = {}
    for node in tree.body:
        if isinstance(node, ast.ClassDef):
            members = set()
            for item in node.body:
                if isinstance(item, ast.FunctionDef):
                    members.add(item.name)
                elif isinstance(item, ast.AnnAssign) and isinstance(item.target, ast.Name):
                    members.add(item.target.id)
            names[node.name] = members
    return names


def test_module_has_contract():
    for cls, members in CONTRACT.items():
        assert hasattr(md, cls), cls
        for m in members:
            assert hasattr(getattr(md, cls), m), f"{cls}.{m}"


def test_pyi_has_contract():
    stubs = pyi_names()
    for cls, members in CONTRACT.items():
        assert cls in stubs, cls
        for m in members:
            assert m in stubs[cls], f"{cls}.{m} no .pyi"


def test_docs_visible():
    assert md.Player.__doc__
    assert md.Player.wait.__doc__ and "timeout" in md.Player.wait.__doc__
