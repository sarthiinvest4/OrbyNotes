"""Verify local Ollama connectivity, llama3.2:3b chat, and nomic-embed-text embeddings."""

from __future__ import annotations

import json
import os
import sys
import urllib.error
import urllib.request

OLLAMA_URL = os.environ.get("ORBYNOTES_OLLAMA_URL", "http://127.0.0.1:11434").rstrip("/")
LLM_MODEL = os.environ.get("ORBYNOTES_LLM_MODEL", "llama3.2:3b")
EMBED_MODEL = os.environ.get("ORBYNOTES_EMBED_MODEL", "nomic-embed-text")


def http_json(url: str, payload: dict | None = None, timeout: int = 30) -> dict:
    data = json.dumps(payload).encode("utf-8") if payload is not None else None
    headers = {"Content-Type": "application/json"} if payload is not None else {}
    req = urllib.request.Request(url, data=data, headers=headers)
    with urllib.request.urlopen(req, timeout=timeout) as resp:
        return json.loads(resp.read().decode("utf-8"))


def main() -> int:
    if not (OLLAMA_URL.startswith("http://127.0.0.1") or OLLAMA_URL.startswith("http://localhost")):
        print(f"[FAIL] Non-local Ollama URL blocked by privacy policy: {OLLAMA_URL}")
        return 1

    try:
        tags = http_json(f"{OLLAMA_URL}/api/tags", timeout=5)
    except Exception as exc:
        print(f"[FAIL] Ollama unreachable at {OLLAMA_URL}: {exc}")
        print("Install & start Ollama: winget install Ollama.Ollama && ollama serve")
        return 1

    installed = [m.get("name", "") for m in tags.get("models", [])]
    print(f"[OK] Ollama reachable at {OLLAMA_URL}. Installed models: {installed}")

    for req in (LLM_MODEL, EMBED_MODEL):
        if not any(m == req or m.startswith(f"{req}:") for m in installed):
            print(f"[FAIL] Missing required model '{req}'. Run: ollama pull {req}")
            return 1

    chat_res = http_json(
        f"{OLLAMA_URL}/api/chat",
        {"model": LLM_MODEL, "messages": [{"role": "user", "content": "Say OK in one word."}], "stream": False},
        timeout=60,
    )
    print(f"[OK] Chat ({LLM_MODEL}): {chat_res.get('message', {}).get('content', '').strip()}")

    try:
        emb_res = http_json(
            f"{OLLAMA_URL}/api/embed",
            {"model": EMBED_MODEL, "input": "OrbyNotes local-first verification"},
            timeout=30,
        )
        dims = len(emb_res["embeddings"][0])
    except urllib.error.HTTPError:
        emb_res = http_json(
            f"{OLLAMA_URL}/api/embeddings",
            {"model": EMBED_MODEL, "prompt": "OrbyNotes local-first verification"},
            timeout=30,
        )
        dims = len(emb_res["embedding"])

    print(f"[OK] Embedding ({EMBED_MODEL}): {dims} dimensions")
    print("[PASS] Ollama verification completed.")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
