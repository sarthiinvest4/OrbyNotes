# OrbyNotes — Phase 0 Foundation

**OrbyNotes** is an offline-first, privacy-first Notes & Knowledge Management desktop application built with **Tauri 2 + React + TypeScript + Rust + SQLite**. Designed for Indian students, UPSC/NEET/JEE aspirants, researchers, self-learners, and knowledge workers.

All notes, SQLite databases, and local AI inference stay strictly on your machine with **zero mandatory cloud services or paid APIs**.

---

## Implemented in Phase 0

- **Tauri 2 Desktop Shell + React TypeScript UI:** Minimal dark-navy workspace with **Home** dashboard and **Markdown Notes** editor (planned modules Scan, Voice, Search, Ask AI, Flashcards, Settings are marked as future phases).
- **Local SQLite Foundation (`data/orbynotes.db`):** Initializes `notes`, `settings`, `app_metadata`, and `notes_fts` (FTS5 prepared with triggers) and verifies read/write operations on startup.
- **Markdown Vault Storage (`vault/`):** Saves notes through Rust Tauri IPC into local SQLite + `vault/*.md` with unique filename generation, empty-title handling, path-traversal protection, and explicit overwrite confirmation.
- **Local Ollama Integration (`http://127.0.0.1:11434`):** Rust backend commands `check_ollama_status`, `ollama_chat` (`llama3.2:3b`), and `ollama_embed` (`nomic-embed-text`) restricted strictly to localhost.
- **Whisper.cpp & Tesseract OCR Detection:** Rust commands and Python verification scripts checking `whisper-cli` + multilingual `ggml-base.bin` (`en` + `hi`) and `tesseract` (`eng` + `hin`).

---

## Prerequisites (Windows)

1. **Node.js 20+ & npm**
2. **Rust Toolchain (`rustup` / `rustc` / `cargo`) + MSVC C++ Build Tools + WebView2**
   ```powershell
   winget install Rustlang.Rustup
   winget install Microsoft.VisualStudio.2022.BuildTools
   ```
   *(In Visual Studio Build Tools, select the **"Desktop development with C++"** workload and Windows 10/11 SDK.)*
3. **Python 3.11+** (for verification scripts)

---

## Installation & Development Commands

```powershell
cd OrbyNotes
npm install

# Frontend TypeScript check & Vite build
npm run build

# Rust backend check
cd src-tauri
cargo check
cd ..

# Launch Tauri 2 Desktop Application
npm run tauri dev
```

---

## Local AI & Media Setup (Offline)

### 1. Ollama (`llama3.2:3b` + `nomic-embed-text`)
```powershell
winget install Ollama.Ollama
ollama serve
ollama pull llama3.2:3b
ollama pull nomic-embed-text
python scripts/verify_ollama.py
```

### 2. Whisper.cpp (Hindi + English STT)
1. Download the Windows release (`whisper-cli.exe`) from `https://github.com/ggerganov/whisper.cpp/releases`.
2. Download the **multilingual** base model `ggml-base.bin` (do not use `ggml-base.en.bin` if Hindi transcription is needed) from `https://huggingface.co/ggerganov/whisper.cpp`.
3. Place `whisper-cli.exe` on `PATH` (or in `OrbyNotes/models/whisper-cli.exe`) and place the model at `OrbyNotes/models/ggml-base.bin`.
4. Verify:
   ```powershell
   python scripts/verify_whisper.py
   ```

### 3. Tesseract OCR (`eng` + `hin`)
1. Install Tesseract on Windows:
   ```powershell
   winget install UB-Mannheim.TesseractOCR
   ```
2. Ensure both `eng.traineddata` and `hin.traineddata` are selected during installation (or copied into `C:\Program Files\Tesseract-OCR\tessdata\`).
3. Verify:
   ```powershell
   python scripts/verify_ocr.py
   ```

---

## Testing Instructions

1. Run `npm run build` to verify TypeScript compilation and Vite bundling.
2. Run `cargo check` inside `src-tauri/` to verify Rust dependencies, SQLite (`rusqlite`), and Tauri 2 bindings.
3. Run `npm run tauri dev` to open the desktop app:
   - Confirm **Offline & SQLite Status** shows **Operational**.
   - Click **Create New Note**, enter a title & Markdown content, click **Save Note**, and confirm the file appears in `vault/` and **Recent Notes**.
   - Attempt to save a new note using an existing filename and verify the overwrite confirmation prompt prevents silent replacement.
   - Check Ollama, Whisper, and OCR cards for live connection status or clear missing-dependency guidance.

---

## Known Limitations (Phase 0)

- Sidebar items **Scan**, **Voice**, **Search**, **Ask AI**, **Flashcards**, and **Settings** are intentionally marked **Planned** for Phases 1+.
- Browser-only preview (`npm run dev`) cannot access Rust IPC / SQLite; always launch with `npm run tauri dev`.

---

## Troubleshooting

- **`cargo` / `rustc` not recognized:** Install Rust via `winget install Rustlang.Rustup`, restart your terminal, and confirm `rustc --version`.
- **Linker (`link.exe`) error during `cargo check`:** Install Visual Studio Build Tools with the C++ desktop workload.
- **Ollama shows "Not Running":** Start `ollama serve` locally; OrbyNotes never blocks startup if Ollama is offline.
- **Whisper / OCR shows "Not Configured":** Install the binaries/models above and click **Refresh** in the OrbyNotes header.

---

## Downloads

- **Releases:** Official installers will be published on the [GitHub Releases](https://github.com/sarthiinvest4/OrbyNotes/releases) page.
- **CI Test Artifacts:** Development and CI build artifacts are currently available under the repository's **Actions** tab.

---

## Code Signing Policy

Free code signing provided by [SignPath.io](https://about.signpath.io/), certificate by [SignPath Foundation](https://signpath.org/).

- **Automated Builds:** Official Windows installers are built and submitted for signing automatically via GitHub Actions (`.github/workflows/windows-ci.yml`) from `main`.
- **Privacy & Security:** OrbyNotes is local-first and offline-capable; it stores notes, databases, and Vault metadata locally on your device and does not automatically upload personal notes or documents to external servers.

---

## License

OrbyNotes is licensed under the **Apache-2.0** license. See [LICENSE](LICENSE) in the repository root for the full text.

