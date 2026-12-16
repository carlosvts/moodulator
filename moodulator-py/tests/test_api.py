"""SC-006 (004): os nomes do contrato existem no módulo e nos stubs (_core.pyi).

010: constantes de faixa e o submódulo mood.
"""

import ast
import subprocess
import sys
from pathlib import Path

import moodulator as md

PYI = Path(__file__).resolve().parents[1] / "python" / "moodulator" / "_core.pyi"

CONTRACT = {
    "PlaybackState": ["Playing", "Paused", "Stopped", "Finished", "DeviceLost", "is_terminal"],
    "BpmSource": ["Given", "Detected", "Unknown"],
    "PlayerOptions": ["max_volume", "bpm", "looping", "rewind_on_end", "tone", "resonance", "pitch", "reverb", "compression"],
    "Status": [
        "state", "position", "duration", "speed_target", "speed", "volume_target", "volume",
        "max_volume", "bpm", "bpm_source", "bpm_confidence", "stream_errors", "buffer_frames", "latency_ms",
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


RANGES = {
    "SPEED": (0.25, 4.0),
    "TONE": (-1.0, 1.0),
    "RESONANCE": (2**-0.5, 4.0),
    "PITCH": (0.5, 2.0),
    "REVERB": (0.0, 1.0),
    "COMPRESSION": (0.0, 1.0),
}


def test_range_constants():
    stubs = ast.parse(PYI.read_text(encoding="utf-8"))
    declared = {n.target.id for n in stubs.body if isinstance(n, ast.AnnAssign)}
    for name, (lo, hi) in RANGES.items():
        assert abs(getattr(md, f"{name}_MIN") - lo) < 1e-6, name
        assert abs(getattr(md, f"{name}_MAX") - hi) < 1e-6, name
        assert {f"{name}_MIN", f"{name}_MAX"} <= declared
        assert f"{name}_MIN" in md.__all__ and f"{name}_MAX" in md.__all__


def test_package_layout():
    # import moodulator continua igual: as classes se apresentam como moodulator.X
    assert md.Player.__module__ == "moodulator"
    assert md.mood.MoodMachine
    for name in md.__all__:
        assert hasattr(md, name), name


def test_docs_visible():
    assert md.Player.__doc__
    assert md.Player.wait.__doc__ and "timeout" in md.Player.wait.__doc__


# 011 (FAIL-003): sem a libasound do sistema, o import diz o que instalar.
FAKE_NO_ALSA = """
import importlib.abc, sys

class NoAlsa(importlib.abc.MetaPathFinder):
    def find_spec(self, name, path, target=None):
        if name == "moodulator._core":
            raise ImportError("libasound.so.2: cannot open shared object file: No such file or directory")

sys.meta_path.insert(0, NoAlsa())
try:
    import moodulator
except ImportError as e:
    print(e)
    print("causa:", e.__cause__)
else:
    print("importou")
"""


def test_missing_alsa_hint():
    out = subprocess.run(
        [sys.executable, "-c", FAKE_NO_ALSA], capture_output=True, text=True, check=True
    ).stdout
    assert "sudo apt install libasound2" in out and "alsa-lib" in out, out
    assert "causa: libasound.so.2" in out, out


def test_other_import_errors_pass_through():
    code = FAKE_NO_ALSA.replace("libasound.so.2: cannot open", "outra coisa quebrou:")
    out = subprocess.run(
        [sys.executable, "-c", code], capture_output=True, text=True, check=True
    ).stdout
    assert out.startswith("outra coisa quebrou"), out


def test_license_files_match():
    """013: o LICENSE do pacote (vai na wheel) é cópia exata do da raiz."""
    pkg = Path(__file__).resolve().parents[1] / "LICENSE"
    root = Path(__file__).resolve().parents[2] / "LICENSE"
    assert pkg.read_bytes() == root.read_bytes()
    text = root.read_text(encoding="utf-8")
    assert "MIT License" in text and "Carlos Vinícius" in text
