import React, { useCallback, useEffect, useMemo, useRef, useState } from "react";
import {
  Bot,
  CheckCircle2,
  Copy,
  Download,
  FilePlus,
  Link2,
  Merge,
  Mic,
  Pause,
  Pencil,
  Play,
  RefreshCw,
  Scissors,
  Search,
  Square,
  Trash2,
  Volume2,
  XCircle,
} from "lucide-react";
import {
  extractWaveformPeaksFromDataUrl,
  listMicrophones,
  LocalWavRecorder,
  type AudioInputDevice,
} from "../services/audioRecorder";
import {
  isTauriRuntime,
  tauriApi,
  type NoteRecord,
  type RecordingDetail,
  type RecordingRecord,
  type TranscriptSegmentRecord,
  type WhisperModelInfo,
  type WhisperStatus,
} from "../services/tauri";

interface VoiceProps {
  whisperStatus: WhisperStatus | null;
  notes: NoteRecord[];
  initialRecordingId?: string | null;
  initialSeekMs?: number | null;
  onRefreshDiagnostics: () => Promise<void>;
  onNoteCreatedOrUpdated: (note: NoteRecord) => Promise<void>;
}

const SPEEDS = [0.75, 1.0, 1.25, 1.5, 2.0];

function formatTime(ms: number): string {
  const secs = Math.max(0, Math.floor(ms / 1000));
  const m = Math.floor(secs / 60);
  const s = secs % 60;
  return `${String(m).padStart(2, "0")}:${String(s).padStart(2, "0")}`;
}

export const Voice: React.FC<VoiceProps> = ({
  whisperStatus,
  notes,
  initialRecordingId,
  initialSeekMs,
  onRefreshDiagnostics,
  onNoteCreatedOrUpdated,
}) => {
  const [recordings, setRecordings] = useState<RecordingRecord[]>([]);
  const [models, setModels] = useState<WhisperModelInfo[]>([]);
  const [activeRec, setActiveRec] = useState<RecordingDetail | null>(null);
  const [audioDataUrl, setAudioDataUrl] = useState<string | null>(null);
  const [waveformPeaks, setWaveformPeaks] = useState<number[]>([]);

  // Microphone & Recording State
  const [mics, setMics] = useState<AudioInputDevice[]>([]);
  const [selectedMicId, setSelectedMicId] = useState("");
  const [recState, setRecState] = useState<"idle" | "recording" | "paused">("idle");
  const [elapsedMs, setElapsedMs] = useState(0);
  const [draftTitle, setDraftTitle] = useState("");
  const [saveRecStatus, setSaveRecStatus] = useState<string | null>(null);

  // Audio Player State
  const [playing, setPlaying] = useState(false);
  const [currentTimeMs, setCurrentTimeMs] = useState(0);
  const [playbackSpeed, setPlaybackSpeed] = useState(1.0);
  const [volume, setVolume] = useState(1.0);

  // Transcription & Segment Editor State
  const [transLang, setTransLang] = useState("auto");
  const [transModel, setTransModel] = useState("");
  const [transcribing, setTranscribing] = useState(false);
  const [pendingConfirmReplaceEdits, setPendingConfirmReplaceEdits] = useState(false);
  const [segmentEdits, setSegmentEdits] = useState<Record<string, string>>({});
  const [showOriginalCompare, setShowOriginalCompare] = useState(false);
  const [transcriptFilter, setTranscriptFilter] = useState("");

  // Optional Local AI Assistant Draft
  const [aiTask, setAiTask] = useState("summarize");
  const [aiDraft, setAiDraft] = useState("");
  const [aiRunning, setAiRunning] = useState(false);

  // Note Linking / Append State
  const [appendNoteId, setAppendNoteId] = useState("");
  const [pendingAppendConfirm, setPendingAppendConfirm] = useState(false);
  const [banner, setBanner] = useState<{ type: "ok" | "err" | "warn"; text: string } | null>(null);

  const recorderRef = useRef<LocalWavRecorder | null>(null);
  const liveCanvasRef = useRef<HTMLCanvasElement | null>(null);
  const playerCanvasRef = useRef<HTMLCanvasElement | null>(null);
  const audioRef = useRef<HTMLAudioElement | null>(null);
  const timerRef = useRef<number | null>(null);
  const recoveryRef = useRef<number | null>(null);
  const rafRef = useRef<number | null>(null);
  const elapsedRef = useRef(0);

  const loadRecordingsAndModels = useCallback(async () => {
    if (!isTauriRuntime()) return;
    const [recs, mods] = await Promise.all([
      tauriApi.listRecordings(),
      tauriApi.getAvailableWhisperModels(),
    ]);
    setRecordings(recs);
    setModels(mods);
    if (!transModel && mods.length > 0) {
      const multi = mods.find((m) => m.multilingual);
      if (multi) setTransModel(multi.name);
    }
  }, [transModel]);

  const openRecording = useCallback(async (recordingId: string, seekMs?: number | null) => {
    setBanner(null);
    setPendingConfirmReplaceEdits(false);
    setAiDraft("");
    const [detail, url] = await Promise.all([
      tauriApi.getRecordingDetail(recordingId),
      tauriApi.readRecordingAudio(recordingId),
    ]);
    setActiveRec(detail);
    setAudioDataUrl(url);
    setPlaying(false);
    setCurrentTimeMs(seekMs ?? 0);

    const editMap: Record<string, string> = {};
    detail.segments.forEach((s) => {
      editMap[s.id] = s.corrected_text || s.original_text;
    });
    setSegmentEdits(editMap);

    extractWaveformPeaksFromDataUrl(url)
      .then(setWaveformPeaks)
      .catch(() => setWaveformPeaks([]));

    if (seekMs !== undefined && seekMs !== null) {
      requestAnimationFrame(() => {
        if (audioRef.current) {
          audioRef.current.currentTime = seekMs / 1000;
        }
      });
    }
  }, []);

  useEffect(() => {
    void loadRecordingsAndModels();
    listMicrophones()
      .then((list) => {
        setMics(list);
        if (list[0]) setSelectedMicId(list[0].deviceId);
      })
      .catch(() => {});
  }, [loadRecordingsAndModels]);

  useEffect(() => {
    if (initialRecordingId) {
      void openRecording(initialRecordingId, initialSeekMs);
    }
  }, [initialRecordingId, initialSeekMs, openRecording]);

  // Cleanup recorder & timers on unmount
  useEffect(() => {
    return () => {
      if (timerRef.current) window.clearInterval(timerRef.current);
      if (recoveryRef.current) window.clearInterval(recoveryRef.current);
      if (rafRef.current) cancelAnimationFrame(rafRef.current);
      void recorderRef.current?.cleanup();
    };
  }, []);

  // Draw playback waveform with current position indicator
  useEffect(() => {
    const canvas = playerCanvasRef.current;
    if (!canvas) return;
    const ctx = canvas.getContext("2d");
    if (!ctx) return;
    const w = canvas.width;
    const h = canvas.height;
    ctx.clearRect(0, 0, w, h);
    ctx.fillStyle = "#020617";
    ctx.fillRect(0, 0, w, h);

    if (waveformPeaks.length === 0) return;
    const dur = activeRec?.recording.duration_ms || 1;
    const progress = Math.min(1, Math.max(0, currentTimeMs / dur));
    const barW = w / waveformPeaks.length;

    waveformPeaks.forEach((pk, idx) => {
      const ratio = idx / waveformPeaks.length;
      const barH = Math.max(4, pk * (h - 14));
      ctx.fillStyle = ratio <= progress ? "#38bdf8" : "#334155";
      ctx.fillRect(idx * barW + 1, (h - barH) / 2, Math.max(2, barW - 2), barH);
    });
  }, [waveformPeaks, currentTimeMs, activeRec?.recording.duration_ms]);

  // Sync audio playback speed & volume
  useEffect(() => {
    if (audioRef.current) {
      audioRef.current.playbackRate = playbackSpeed;
      audioRef.current.volume = volume;
    }
  }, [playbackSpeed, volume, audioDataUrl]);

  const drawLiveWaveform = (analyser: AnalyserNode) => {
    const data = new Uint8Array(analyser.fftSize);
    const draw = () => {
      const canvas = liveCanvasRef.current;
      if (!canvas || !recorderRef.current) return;
      const ctx = canvas.getContext("2d");
      if (!ctx) return;
      analyser.getByteTimeDomainData(data);

      ctx.fillStyle = "#020617";
      ctx.fillRect(0, 0, canvas.width, canvas.height);
      ctx.lineWidth = 2;
      ctx.strokeStyle = "#38bdf8";
      ctx.beginPath();

      const slice = canvas.width / data.length;
      let x = 0;
      for (let i = 0; i < data.length; i++) {
        const v = data[i] / 128.0;
        const y = (v * canvas.height) / 2;
        if (i === 0) ctx.moveTo(x, y);
        else ctx.lineTo(x, y);
        x += slice;
      }
      ctx.lineTo(canvas.width, canvas.height / 2);
      ctx.stroke();
      rafRef.current = requestAnimationFrame(draw);
    };
    rafRef.current = requestAnimationFrame(draw);
  };

  const handleStartRecording = async () => {
    setBanner(null);
    setSaveRecStatus(null);
    const recorder = new LocalWavRecorder();
    recorderRef.current = recorder;

    try {
      const analyser = await recorder.start(selectedMicId || undefined, () => {
        setBanner({
          type: "warn",
          text: "Microphone disconnected during recording. Saving captured audio...",
        });
        void handleStopAndSaveRecording();
      });

      // Refresh mic labels after permission grant
      listMicrophones().then(setMics).catch(() => {});

      setRecState("recording");
      setElapsedMs(0);
      elapsedRef.current = 0;
      drawLiveWaveform(analyser);

      timerRef.current = window.setInterval(() => {
        setElapsedMs((prev) => {
          const next = prev + 250;
          elapsedRef.current = next;
          return next;
        });
      }, 250);

      // Periodic recovery snapshot into audio/temp/ so unexpected shutdown preserves audio
      recoveryRef.current = window.setInterval(() => {
        const snap = recorder.snapshotWavBase64();
        if (snap && isTauriRuntime()) {
          void tauriApi.saveTempRecoveryWav(snap).catch(() => {});
        }
      }, 5000);
    } catch (err) {
      await recorder.cleanup();
      recorderRef.current = null;
      setBanner({
        type: "err",
        text: `Microphone unavailable or permission denied: ${err instanceof Error ? err.message : String(err)}`,
      });
    }
  };

  const handlePauseResume = () => {
    if (!recorderRef.current) return;
    if (recState === "recording") {
      recorderRef.current.pause();
      if (timerRef.current) {
        window.clearInterval(timerRef.current);
        timerRef.current = null;
      }
      setRecState("paused");
    } else if (recState === "paused") {
      recorderRef.current.resume();
      timerRef.current = window.setInterval(() => {
        setElapsedMs((prev) => {
          const next = prev + 250;
          elapsedRef.current = next;
          return next;
        });
      }, 250);
      setRecState("recording");
    }
  };

  const handleStopAndSaveRecording = async () => {
    const recorder = recorderRef.current;
    if (!recorder) return;
    if (timerRef.current) window.clearInterval(timerRef.current);
    if (recoveryRef.current) window.clearInterval(recoveryRef.current);
    if (rafRef.current) cancelAnimationFrame(rafRef.current);
    timerRef.current = null;
    recoveryRef.current = null;
    setRecState("idle");

    try {
      setSaveRecStatus("Encoding 16kHz WAV...");
      const wavB64 = await recorder.stopAndExportWavBase64();
      recorderRef.current = null;

      if (!isTauriRuntime()) {
        setSaveRecStatus("Recorded locally (launch `npm run tauri dev` to save to SQLite/audio/).");
        return;
      }
      const saved = await tauriApi.saveRecordingWav({
        title: draftTitle.trim() || null,
        wavBase64: wavB64,
        durationMs: elapsedRef.current,
      });
      await tauriApi.clearTempRecoveryWav().catch(() => {});
      setDraftTitle("");
      setSaveRecStatus(`Saved ${saved.recording.file_path}`);
      await loadRecordingsAndModels();
      await openRecording(saved.recording.id);
    } catch (err) {
      setSaveRecStatus(null);
      setBanner({ type: "err", text: err instanceof Error ? err.message : String(err) });
    }
  };

  const handleCancelRecording = async () => {
    if (!window.confirm("Discard the current unsaved recording?")) return;
    if (timerRef.current) window.clearInterval(timerRef.current);
    if (recoveryRef.current) window.clearInterval(recoveryRef.current);
    if (rafRef.current) cancelAnimationFrame(rafRef.current);
    await recorderRef.current?.cleanup();
    recorderRef.current = null;
    await tauriApi.clearTempRecoveryWav().catch(() => {});
    setRecState("idle");
    setElapsedMs(0);
    setSaveRecStatus("Recording cancelled.");
  };

  const jumpToTimestamp = (startMs: number) => {
    const audio = audioRef.current;
    if (!audio) return;
    audio.currentTime = startMs / 1000;
    setCurrentTimeMs(startMs);
    void audio.play();
    setPlaying(true);
  };

  const handleRunTranscription = async (confirmReplaceEdits = false) => {
    if (!activeRec) return;
    setTranscribing(true);
    setBanner(null);
    try {
      const updated = await tauriApi.transcribeAudio({
        recordingId: activeRec.recording.id,
        language: transLang,
        modelName: transModel || null,
        confirmReplaceEdits,
      });
      setPendingConfirmReplaceEdits(false);
      await openRecording(updated.recording.id);
      setBanner({
        type: "ok",
        text: `Transcribed ${updated.segments.length} timestamped segment(s).`,
      });
    } catch (err) {
      const msg = err instanceof Error ? err.message : String(err);
      if (msg.startsWith("EDITS_CONFIRMATION_REQUIRED:")) {
        setPendingConfirmReplaceEdits(true);
        setBanner({
          type: "warn",
          text: msg.replace("EDITS_CONFIRMATION_REQUIRED:", "").trim(),
        });
      } else {
        setBanner({ type: "err", text: msg });
      }
    } finally {
      setTranscribing(false);
    }
  };

  const totalDurationAllMs = useMemo(
    () => recordings.reduce((acc, r) => acc + r.duration_ms, 0),
    [recordings]
  );

  const activeSegmentId = useMemo(() => {
    if (!activeRec) return null;
    const hit = activeRec.segments.find(
      (s) => currentTimeMs >= s.start_ms && currentTimeMs <= s.end_ms
    );
    return hit?.id ?? null;
  }, [activeRec, currentTimeMs]);

  const filteredSegments: TranscriptSegmentRecord[] = useMemo(() => {
    if (!activeRec) return [];
    const q = transcriptFilter.trim().toLowerCase();
    if (!q) return activeRec.segments;
    return activeRec.segments.filter((s) => {
      const txt = (segmentEdits[s.id] ?? s.corrected_text ?? s.original_text).toLowerCase();
      return txt.includes(q);
    });
  }, [activeRec, transcriptFilter, segmentEdits]);

  const exportTranscriptFile = (ext: "md" | "txt") => {
    if (!activeRec) return;
    const lines = activeRec.segments.map((s) => {
      const txt = segmentEdits[s.id] ?? s.corrected_text ?? s.original_text;
      return `[${formatTime(s.start_ms)}] ${txt}`;
    });
    const body =
      ext === "md"
        ? `# ${activeRec.recording.title}\n\n${aiDraft ? `## Summary\n\n${aiDraft}\n\n` : ""}## Transcript\n\n${lines.join("\n\n")}`
        : lines.join("\n");
    const blob = new Blob([body], { type: "text/plain;charset=utf-8" });
    const url = URL.createObjectURL(blob);
    const a = document.createElement("a");
    a.href = url;
    a.download = `${activeRec.recording.title.replace(/[^a-zA-Z0-9_-]+/g, "_")}.${ext}`;
    a.click();
    URL.revokeObjectURL(url);
  };

  return (
    <div className="content-scroll" style={{ display: "flex", flexDirection: "column", gap: 14 }}>
      {/* Voice Dashboard & Live Recorder Header */}
      <div className="card" style={{ gap: 12 }}>
        <div className="card-head">
          <div className="card-title">
            <Mic size={17} color="#38bdf8" />
            <span>Voice Notes &amp; Local Whisper Transcription (Phase 3)</span>
          </div>
          <div style={{ display: "flex", gap: 8, alignItems: "center", fontSize: 12, color: "#94a3b8" }}>
            <span>
              Recordings: <strong>{recordings.length}</strong> ({formatTime(totalDurationAllMs)} total)
            </span>
            <button type="button" className="btn btn-sm" onClick={() => void onRefreshDiagnostics()}>
              <RefreshCw size={13} />
            </button>
          </div>
        </div>

        <div style={{ display: "flex", flexWrap: "wrap", gap: 12, fontSize: 12, color: "#94a3b8" }}>
          <span>
            Whisper Engine:{" "}
            <strong style={{ color: whisperStatus?.available ? "#34d399" : "#fbbf24" }}>
              {whisperStatus?.available ? "Ready" : "Not Configured"}
            </strong>
          </span>
          <span>
            Multilingual Models:{" "}
            <strong>
              {models.filter((m) => m.multilingual).length > 0
                ? models
                    .filter((m) => m.multilingual)
                    .map((m) => `${m.name} (${m.size_mb} MB)`)
                    .join(", ")
                : "None detected (recommend ggml-tiny.bin for 8GB RAM)"}
            </strong>
          </span>
        </div>

        {whisperStatus?.error && (
          <div className="banner-notice banner-warn">
            {whisperStatus.error} — {whisperStatus.install_instructions}
          </div>
        )}

        {/* Microphone Selection & Recording Controls */}
        <div
          style={{
            display: "flex",
            flexWrap: "wrap",
            gap: 8,
            alignItems: "center",
            padding: 10,
            borderRadius: 9,
            background: "#0b1120",
            border: "1px solid rgba(148,163,184,0.16)",
          }}
        >
          <select
            className="input-control"
            value={selectedMicId}
            disabled={recState !== "idle"}
            onChange={(e) => setSelectedMicId(e.target.value)}
            aria-label="Select microphone"
          >
            {mics.length === 0 ? (
              <option value="">Default Microphone</option>
            ) : (
              mics.map((m) => (
                <option key={m.deviceId} value={m.deviceId}>
                  {m.label}
                </option>
              ))
            )}
          </select>

          <input
            type="text"
            className="input-control"
            style={{ width: 200 }}
            value={draftTitle}
            disabled={recState !== "idle" && false}
            onChange={(e) => setDraftTitle(e.target.value)}
            placeholder="Recording title (optional)..."
          />

          {recState === "idle" ? (
            <button type="button" className="btn btn-primary btn-sm" onClick={() => void handleStartRecording()}>
              <Mic size={14} /> Start Recording
            </button>
          ) : (
            <>
              <button type="button" className="btn btn-sm" onClick={handlePauseResume}>
                {recState === "recording" ? <Pause size={14} /> : <Play size={14} />}
                {recState === "recording" ? "Pause" : "Resume"}
              </button>
              <button type="button" className="btn btn-primary btn-sm" onClick={() => void handleStopAndSaveRecording()}>
                <Square size={14} /> Stop &amp; Save
              </button>
              <button type="button" className="btn btn-danger btn-sm" onClick={() => void handleCancelRecording()}>
                <XCircle size={14} /> Cancel
              </button>
            </>
          )}

          <span
            style={{
              marginLeft: "auto",
              fontFamily: "monospace",
              fontSize: 13,
              fontWeight: 700,
              color: recState === "recording" ? "#f87171" : recState === "paused" ? "#fbbf24" : "#94a3b8",
            }}
          >
            {recState === "recording" ? "● REC " : recState === "paused" ? "❚❚ PAUSED " : ""}
            {formatTime(elapsedMs)}
          </span>
        </div>

        {recState !== "idle" && (
          <canvas
            ref={liveCanvasRef}
            width={720}
            height={68}
            style={{ width: "100%", height: 68, borderRadius: 8, border: "1px solid rgba(56,189,248,0.25)" }}
          />
        )}

        {saveRecStatus && <div style={{ fontSize: 12, color: "#34d399" }}>{saveRecStatus}</div>}
        {banner && (
          <div className={`banner-notice ${banner.type === "ok" ? "banner-ok" : banner.type === "warn" ? "banner-warn" : "banner-err"}`}>
            {banner.text}
          </div>
        )}
      </div>

      {/* 3-Pane Transcription Workspace */}
      <div
        style={{
          display: "grid",
          gridTemplateColumns: "240px 1fr 1.25fr",
          gap: 14,
          minHeight: 500,
        }}
      >
        {/* LEFT: Recording List & Details */}
        <aside className="card" style={{ padding: 10, overflowY: "auto" }}>
          <strong style={{ fontSize: 12 }}>Recordings ({recordings.length})</strong>
          {recordings.length === 0 ? (
            <div className="card-body">No local recordings yet. Record audio above to start.</div>
          ) : (
            <div style={{ display: "flex", flexDirection: "column", gap: 6 }}>
              {recordings.map((r) => (
                <div
                  key={r.id}
                  onClick={() => void openRecording(r.id)}
                  style={{
                    padding: 8,
                    borderRadius: 8,
                    cursor: "pointer",
                    border:
                      activeRec?.recording.id === r.id
                        ? "1px solid #38bdf8"
                        : "1px solid rgba(148,163,184,0.16)",
                    background:
                      activeRec?.recording.id === r.id ? "rgba(56,189,248,0.1)" : "#0b1120",
                  }}
                >
                  <div style={{ fontSize: 12.5, fontWeight: 600 }}>{r.title}</div>
                  <div style={{ fontSize: 11, color: "#94a3b8", marginTop: 2 }}>
                    {formatTime(r.duration_ms)} · {Math.max(1, Math.round(r.file_size / 1024))} KB
                  </div>
                </div>
              ))}
            </div>
          )}

          {activeRec && (
            <div style={{ marginTop: "auto", paddingTop: 10, borderTop: "1px solid rgba(148,163,184,0.16)", fontSize: 11.5, color: "#94a3b8", display: "flex", flexDirection: "column", gap: 6 }}>
              <div>Format: {activeRec.recording.audio_format.toUpperCase()} ({activeRec.recording.sample_rate} Hz, {activeRec.recording.channels}ch)</div>
              <div>File: {activeRec.recording.file_path}</div>
              <div style={{ display: "flex", gap: 6 }}>
                <button
                  type="button"
                  className="btn btn-sm"
                  onClick={async () => {
                    const next = window.prompt("Rename recording:", activeRec.recording.title);
                    if (next && next.trim()) {
                      await tauriApi.renameRecording(activeRec.recording.id, next.trim());
                      await loadRecordingsAndModels();
                      await openRecording(activeRec.recording.id);
                    }
                  }}
                >
                  <Pencil size={12} /> Rename
                </button>
                <button
                  type="button"
                  className="btn btn-danger btn-sm"
                  onClick={async () => {
                    if (window.confirm(`Delete recording "${activeRec.recording.title}"?`)) {
                      await tauriApi.deleteRecording(activeRec.recording.id, true);
                      setActiveRec(null);
                      setAudioDataUrl(null);
                      await loadRecordingsAndModels();
                    }
                  }}
                >
                  <Trash2 size={12} /> Delete
                </button>
              </div>
            </div>
          )}
        </aside>

        {/* CENTER: Local Audio Player, Waveform & AI Assistant */}
        <section className="card" style={{ gap: 12 }}>
          <div className="card-head">
            <strong style={{ fontSize: 13 }}>
              {activeRec ? activeRec.recording.title : "Audio Player"}
            </strong>
            <span style={{ fontSize: 11.5, color: "#94a3b8" }}>
              {formatTime(currentTimeMs)} / {formatTime(activeRec?.recording.duration_ms ?? 0)}
            </span>
          </div>

          {audioDataUrl ? (
            <>
              <audio
                ref={audioRef}
                src={audioDataUrl}
                onTimeUpdate={() => {
                  if (audioRef.current) {
                    setCurrentTimeMs(Math.round(audioRef.current.currentTime * 1000));
                  }
                }}
                onEnded={() => setPlaying(false)}
              />

              <canvas
                ref={playerCanvasRef}
                width={540}
                height={90}
                style={{ width: "100%", height: 90, borderRadius: 8, cursor: "pointer" }}
                onClick={(e) => {
                  if (!activeRec || !audioRef.current) return;
                  const rect = e.currentTarget.getBoundingClientRect();
                  const ratio = Math.min(1, Math.max(0, (e.clientX - rect.left) / rect.width));
                  const targetMs = ratio * activeRec.recording.duration_ms;
                  audioRef.current.currentTime = targetMs / 1000;
                  setCurrentTimeMs(targetMs);
                }}
                title="Click waveform to seek"
              />

              <input
                type="range"
                min={0}
                max={Math.max(100, activeRec?.recording.duration_ms ?? 100)}
                value={currentTimeMs}
                onChange={(e) => {
                  const ms = Number(e.target.value);
                  setCurrentTimeMs(ms);
                  if (audioRef.current) audioRef.current.currentTime = ms / 1000;
                }}
                aria-label="Audio timeline"
              />

              <div style={{ display: "flex", flexWrap: "wrap", gap: 6, alignItems: "center" }}>
                <button
                  type="button"
                  className="btn btn-primary btn-sm"
                  onClick={() => {
                    const a = audioRef.current;
                    if (!a) return;
                    if (playing) {
                      a.pause();
                      setPlaying(false);
                    } else {
                      void a.play();
                      setPlaying(true);
                    }
                  }}
                >
                  {playing ? <Pause size={13} /> : <Play size={13} />}
                  {playing ? "Pause" : "Play"}
                </button>
                <button
                  type="button"
                  className="btn btn-sm"
                  onClick={() => {
                    const a = audioRef.current;
                    if (!a) return;
                    a.pause();
                    a.currentTime = 0;
                    setPlaying(false);
                    setCurrentTimeMs(0);
                  }}
                >
                  <Square size={13} /> Stop
                </button>

                <select
                  className="input-control"
                  value={playbackSpeed}
                  onChange={(e) => setPlaybackSpeed(Number(e.target.value))}
                  aria-label="Playback speed"
                >
                  {SPEEDS.map((s) => (
                    <option key={s} value={s}>
                      {s}x
                    </option>
                  ))}
                </select>

                <label style={{ display: "flex", alignItems: "center", gap: 4, fontSize: 11.5, marginLeft: "auto" }}>
                  <Volume2 size={13} />
                  <input
                    type="range"
                    min={0}
                    max={1}
                    step={0.05}
                    value={volume}
                    onChange={(e) => setVolume(Number(e.target.value))}
                    style={{ width: 70 }}
                  />
                </label>
              </div>
            </>
          ) : (
            <div className="card-body">Select a recording to load its waveform and playback controls.</div>
          )}

          {/* Optional Local Ollama Voice Assistant (Explicit User Action Only) */}
          {activeRec && (
            <div style={{ marginTop: 8, paddingTop: 10, borderTop: "1px solid rgba(148,163,184,0.16)", display: "flex", flexDirection: "column", gap: 8 }}>
              <div style={{ display: "flex", alignItems: "center", justifyContent: "space-between", gap: 6 }}>
                <span style={{ fontSize: 12, fontWeight: 600, display: "flex", alignItems: "center", gap: 5 }}>
                  <Bot size={14} color="#38bdf8" /> Optional AI Voice Assistant (Draft)
                </span>
                <div style={{ display: "flex", gap: 6 }}>
                  <select className="input-control" value={aiTask} onChange={(e) => setAiTask(e.target.value)}>
                    <option value="summarize">Summarize</option>
                    <option value="key_points">Key Points</option>
                    <option value="action_items">Action Items</option>
                    <option value="revision_notes">Revision Notes</option>
                    <option value="qa_pairs">Q&amp;A Pairs</option>
                    <option value="structured_notes">Structured Lecture Notes</option>
                  </select>
                  <button
                    type="button"
                    className="btn btn-sm"
                    disabled={aiRunning || transcribing || activeRec.segments.length === 0}
                    onClick={async () => {
                      setAiRunning(true);
                      setBanner(null);
                      try {
                        const res = await tauriApi.aiAssistTranscript(activeRec.recording.id, aiTask);
                        setAiDraft(res.response);
                      } catch (err) {
                        setBanner({ type: "err", text: err instanceof Error ? err.message : String(err) });
                      } finally {
                        setAiRunning(false);
                      }
                    }}
                  >
                    {aiRunning ? "Generating..." : "Run Ollama"}
                  </button>
                </div>
              </div>
              {aiDraft && (
                <textarea
                  className="markdown-textarea"
                  style={{ minHeight: 110, border: "1px solid rgba(148,163,184,0.18)", borderRadius: 8 }}
                  value={aiDraft}
                  onChange={(e) => setAiDraft(e.target.value)}
                  placeholder="Optional AI draft output..."
                />
              )}
            </div>
          )}
        </section>

        {/* RIGHT: Timestamped Transcription Editor & Notes Integration */}
        <section className="card" style={{ gap: 10 }}>
          <div className="card-head">
            <strong style={{ fontSize: 13 }}>Transcription Editor</strong>
            <div style={{ display: "flex", gap: 6 }}>
              <select className="input-control" value={transLang} onChange={(e) => setTransLang(e.target.value)} aria-label="Transcription language">
                <option value="auto">Hindi + English (auto)</option>
                <option value="hi">Hindi (hi)</option>
                <option value="en">English (en)</option>
              </select>
              {models.length > 0 && (
                <select className="input-control" value={transModel} onChange={(e) => setTransModel(e.target.value)} aria-label="Whisper model">
                  {models.map((m) => (
                    <option key={m.name} value={m.name} disabled={!m.multilingual}>
                      {m.name} {m.recommended_for_8gb ? "(8GB Rec)" : ""} {!m.multilingual ? "(EN-only)" : ""}
                    </option>
                  ))}
                </select>
              )}
            </div>
          </div>

          {activeRec && (
            <>
              <div style={{ display: "flex", flexWrap: "wrap", gap: 6, alignItems: "center" }}>
                {!transcribing ? (
                  <button
                    type="button"
                    className="btn btn-primary btn-sm"
                    onClick={() => void handleRunTranscription(false)}
                  >
                    <Play size={13} /> Transcribe (whisper.cpp)
                  </button>
                ) : (
                  <button
                    type="button"
                    className="btn btn-danger btn-sm"
                    onClick={() => void tauriApi.cancelTranscription()}
                  >
                    <XCircle size={13} /> Cancel Transcription
                  </button>
                )}

                <button
                  type="button"
                  className="btn btn-sm"
                  onClick={() => setShowOriginalCompare((v) => !v)}
                >
                  {showOriginalCompare ? "Hide Original" : "Compare Original"}
                </button>
                <button type="button" className="btn btn-sm" onClick={() => exportTranscriptFile("md")}>
                  <Download size={12} /> .md
                </button>
                <button type="button" className="btn btn-sm" onClick={() => exportTranscriptFile("txt")}>
                  <Download size={12} /> .txt
                </button>
                <button
                  type="button"
                  className="btn btn-sm"
                  onClick={() => {
                    const txt = activeRec.segments
                      .map((s) => `[${formatTime(s.start_ms)}] ${segmentEdits[s.id] ?? s.corrected_text}`)
                      .join("\n");
                    void navigator.clipboard.writeText(txt);
                  }}
                >
                  <Copy size={12} />
                </button>
              </div>

              {pendingConfirmReplaceEdits && (
                <div className="banner-notice banner-warn" style={{ display: "flex", justifyContent: "space-between", alignItems: "center", gap: 8 }}>
                  <span>Re-running will replace your manually edited segments. Proceed?</span>
                  <div style={{ display: "flex", gap: 6 }}>
                    <button type="button" className="btn btn-sm" onClick={() => setPendingConfirmReplaceEdits(false)}>
                      Keep Edits
                    </button>
                    <button type="button" className="btn btn-primary btn-sm" onClick={() => void handleRunTranscription(true)}>
                      Replace &amp; Re-Transcribe
                    </button>
                  </div>
                </div>
              )}

              <div style={{ position: "relative" }}>
                <Search size={13} style={{ position: "absolute", left: 9, top: 8, color: "#64748b" }} />
                <input
                  type="text"
                  className="input-control"
                  style={{ width: "100%", paddingLeft: 28 }}
                  value={transcriptFilter}
                  onChange={(e) => setTranscriptFilter(e.target.value)}
                  placeholder="Filter segments inside this transcript..."
                />
              </div>

              <div style={{ flex: 1, overflowY: "auto", display: "flex", flexDirection: "column", gap: 8, maxHeight: 280 }}>
                {filteredSegments.length === 0 ? (
                  <div style={{ fontSize: 12, color: "#64748b" }}>
                    No transcript segments yet. Click <strong>Transcribe (whisper.cpp)</strong> when Whisper is configured.
                  </div>
                ) : (
                  filteredSegments.map((seg, idx) => {
                    const isCurrent = seg.id === activeSegmentId;
                    const editedVal = segmentEdits[seg.id] ?? seg.corrected_text;
                    const nextSeg = activeRec.segments[idx + 1];
                    return (
                      <div
                        key={seg.id}
                        style={{
                          padding: 8,
                          borderRadius: 8,
                          border: isCurrent
                            ? "1px solid #38bdf8"
                            : "1px solid rgba(148,163,184,0.16)",
                          background: isCurrent ? "rgba(56,189,248,0.09)" : "#0b1120",
                        }}
                      >
                        <div style={{ display: "flex", justifyContent: "space-between", alignItems: "center", marginBottom: 4 }}>
                          <button
                            type="button"
                            className="wikilink-chip"
                            onClick={() => jumpToTimestamp(seg.start_ms)}
                            title="Play from this timestamp"
                          >
                            [{formatTime(seg.start_ms)} - {formatTime(seg.end_ms)}]
                          </button>
                          <div style={{ display: "flex", gap: 4 }}>
                            <button
                              type="button"
                              className="tool-btn"
                              title="Save segment correction"
                              onClick={async () => {
                                await tauriApi.updateTranscriptSegment(seg.id, editedVal);
                                await openRecording(activeRec.recording.id, currentTimeMs);
                                setBanner({ type: "ok", text: "Saved transcript correction." });
                              }}
                            >
                              <CheckCircle2 size={12} color="#34d399" />
                            </button>
                            <button
                              type="button"
                              className="tool-btn"
                              title="Split segment in half"
                              onClick={async () => {
                                const mid = Math.floor(editedVal.length / 2);
                                if (mid > 0) {
                                  const updated = await tauriApi.splitTranscriptSegment(seg.id, mid);
                                  await openRecording(updated.recording.id, currentTimeMs);
                                }
                              }}
                            >
                              <Scissors size={12} />
                            </button>
                            {nextSeg && (
                              <button
                                type="button"
                                className="tool-btn"
                                title="Merge with next segment"
                                onClick={async () => {
                                  const updated = await tauriApi.mergeTranscriptSegments(
                                    activeRec.recording.id,
                                    seg.id,
                                    nextSeg.id
                                  );
                                  await openRecording(updated.recording.id, currentTimeMs);
                                }}
                              >
                                <Merge size={12} />
                              </button>
                            )}
                          </div>
                        </div>

                        {showOriginalCompare && (
                          <div style={{ fontSize: 11, color: "#64748b", marginBottom: 4 }}>
                            Original: {seg.original_text}
                          </div>
                        )}

                        <textarea
                          rows={2}
                          className="input-control"
                          style={{ width: "100%", resize: "vertical" }}
                          value={editedVal}
                          onChange={(e) =>
                            setSegmentEdits((prev) => ({ ...prev, [seg.id]: e.target.value }))
                          }
                        />
                      </div>
                    );
                  })
                )}
              </div>

              {/* Convert / Link Transcript to Notes */}
              <div style={{ paddingTop: 8, borderTop: "1px solid rgba(148,163,184,0.16)", display: "flex", flexDirection: "column", gap: 6 }}>
                <button
                  type="button"
                  className="btn btn-primary btn-sm"
                  onClick={async () => {
                    const note = await tauriApi.saveTranscriptAsNote({
                      recordingId: activeRec.recording.id,
                      summaryDraft: aiDraft || null,
                    });
                    await onNoteCreatedOrUpdated(note);
                    setBanner({
                      type: "ok",
                      text: `Saved voice note & transcript as "${note.title}" (${note.file_path}).`,
                    });
                  }}
                >
                  <FilePlus size={13} /> Save Transcript as New Markdown Note
                </button>

                <div style={{ display: "flex", gap: 6 }}>
                  <select
                    className="input-control"
                    style={{ flex: 1 }}
                    value={appendNoteId}
                    onChange={(e) => {
                      setAppendNoteId(e.target.value);
                      setPendingAppendConfirm(false);
                    }}
                  >
                    <option value="">Link / Append to existing note...</option>
                    {notes.map((n) => (
                      <option key={n.id} value={n.id}>
                        {n.title}
                      </option>
                    ))}
                  </select>
                  <button
                    type="button"
                    className="btn btn-sm"
                    disabled={!appendNoteId}
                    onClick={() => setPendingAppendConfirm(true)}
                  >
                    <Link2 size={13} /> Append
                  </button>
                </div>

                {pendingAppendConfirm && appendNoteId && (
                  <div className="banner-notice banner-warn" style={{ display: "flex", justifyContent: "space-between", alignItems: "center", gap: 8 }}>
                    <span>Confirm appending transcript to this existing note?</span>
                    <div style={{ display: "flex", gap: 6 }}>
                      <button type="button" className="btn btn-sm" onClick={() => setPendingAppendConfirm(false)}>
                        Cancel
                      </button>
                      <button
                        type="button"
                        className="btn btn-primary btn-sm"
                        onClick={async () => {
                          const updated = await tauriApi.appendTranscriptToNote({
                            recordingId: activeRec.recording.id,
                            noteId: appendNoteId,
                            summaryDraft: aiDraft || null,
                            confirmAppend: true,
                          });
                          setPendingAppendConfirm(false);
                          await onNoteCreatedOrUpdated(updated);
                          setBanner({
                            type: "ok",
                            text: `Appended transcript and linked audio to "${updated.title}".`,
                          });
                        }}
                      >
                        Confirm Append &amp; Link
                      </button>
                    </div>
                  </div>
                )}
              </div>
            </>
          )}
        </section>
      </div>
    </div>
  );
};
