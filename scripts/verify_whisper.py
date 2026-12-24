"""Verify local whisper.cpp executable and multilingual base model (Hindi + English)."""

from __future__ import annotations

import os
import shutil
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]


def find_whisper_bin() -> str | None:
    custom = os.environ.get("ORBYNOTES_WHISPER_BIN", "").strip()
    if custom and Path(custom).is_file():
        return custom
    for local in (
        ROOT / "models" / "whisper-cli.exe",
        ROOT / "models" / "whisper-cli",
        ROOT / "models" / "main.exe",
    ):
        if local.is_file():
            return str(local)
    for name in ("whisper-cli", "whisper-cpp", "whisper"):
        found = shutil.which(name)
        if found:
            return found
    return None


def find_multilingual_model() -> Path | None:
    custom = os.environ.get("ORBYNOTES_WHISPER_MODEL", "").strip()
    candidates = []
    if custom:
        candidates.append(Path(custom))
    candidates.extend([
        ROOT / "models" / "ggml-base.bin",
        ROOT / "models" / "whisper" / "ggml-base.bin",
        Path.home() / ".cache" / "whisper" / "ggml-base.bin",
    ])
    for c in candidates:
        if c.is_file():
            return c
    return None


def main() -> int:
    exe = find_whisper_bin()
    model = find_multilingual_model()

    if not exe:
        print("[FAIL] whisper.cpp executable (`whisper-cli`) not found.")
    else:
        print(f"[OK] whisper.cpp executable: {exe}")

    if not model:
        print("[FAIL] Multilingual base model (`ggml-base.bin`) not found.")
    else:
        print(f"[OK] Multilingual base model: {model}")

    if not exe or not model:
        print("\nSetup instructions (Hindi + English offline STT):")
        print("  1. Build or download whisper.cpp Windows binary (whisper-cli.exe)")
        print("     https://github.com/ggerganov/whisper.cpp/releases")
        print("  2. Download multilingual base model `ggml-base.bin` (NOT base.en):")
        print("     Place at: OrbyNotes/models/ggml-base.bin")
        print("  3. Optional: pass a local .wav path to test transcription:")
        print("     python scripts/verify_whisper.py path/to/sample.wav")
        return 1

    if len(sys.argv) > 1:
        audio_path = Path(sys.argv[1])
        if not audio_path.is_file():
            print(f"[FAIL] Audio file not found: {audio_path}")
            return 1
        res = subprocess.run(
            [exe, "-m", str(model), "-f", str(audio_path), "-l", "auto", "-nt"],
            capture_output=True,
            text=True,
            check=False,
        )
        if res.returncode != 0:
            print(f"[FAIL] whisper.cpp failed: {res.stderr.strip()}")
            return 1
        print(f"[OK] Transcription output:\n{res.stdout.strip()}")

    print("[PASS] whisper.cpp detection succeeded.")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
