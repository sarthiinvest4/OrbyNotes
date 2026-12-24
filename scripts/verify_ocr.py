"""Verify local Tesseract OCR installation and English + Hindi language packs (eng + hin)."""

from __future__ import annotations

import os
import shutil
import subprocess
import sys
from pathlib import Path


def find_tesseract() -> str | None:
    custom = os.environ.get("ORBYNOTES_TESSERACT_BIN", "").strip()
    if custom and Path(custom).is_file():
        return custom
    found = shutil.which("tesseract")
    if found:
        return found
    for win_path in (
        Path(r"C:\Program Files\Tesseract-OCR\tesseract.exe"),
        Path(r"C:\Program Files (x86)\Tesseract-OCR\tesseract.exe"),
    ):
        if win_path.is_file():
            return str(win_path)
    return None


def main() -> int:
    exe = find_tesseract()
    if not exe:
        print("[FAIL] Tesseract OCR executable not found.")
        print("Install on Windows: winget install UB-Mannheim.TesseractOCR")
        print("Include Hindi (hin) and English (eng) traineddata packs during setup.")
        return 1

    ver = subprocess.run([exe, "--version"], capture_output=True, text=True, check=False)
    print(f"[OK] Tesseract: {ver.stdout.splitlines()[0] if ver.stdout else exe}")

    langs_proc = subprocess.run([exe, "--list-langs"], capture_output=True, text=True, check=False)
    langs = [line.strip() for line in langs_proc.stdout.splitlines()[1:] if line.strip()]
    eng_ok = "eng" in langs
    hin_ok = "hin" in langs
    print(f"[{'OK' if eng_ok else 'FAIL'}] English pack (eng)")
    print(f"[{'OK' if hin_ok else 'FAIL'}] Hindi pack (hin)")

    if not (eng_ok and hin_ok):
        print("Download missing `.traineddata` files into your Tesseract `tessdata` folder.")
        return 1

    if len(sys.argv) > 1:
        img = Path(sys.argv[1])
        if not img.is_file():
            print(f"[FAIL] Sample image not found: {img}")
            return 1
        ocr = subprocess.run(
            [exe, str(img), "stdout", "-l", "eng+hin"],
            capture_output=True,
            text=True,
            check=False,
        )
        if ocr.returncode != 0:
            print(f"[FAIL] OCR failed: {ocr.stderr.strip()}")
            return 1
        print(f"[OK] OCR output (eng+hin):\n{ocr.stdout.strip()}")

    print("[PASS] Tesseract OCR verification succeeded.")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
