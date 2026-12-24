/**
 * Local microphone recorder producing Whisper-compatible 16kHz 16-bit mono RIFF WAV
 * using standard Web Audio API (no cloud calls, no fake waveform data).
 */

export interface AudioInputDevice {
  deviceId: string;
  label: string;
}

export async function listMicrophones(): Promise<AudioInputDevice[]> {
  if (!navigator.mediaDevices?.enumerateDevices) {
    throw new Error("Microphone API is not supported in this runtime.");
  }
  const devices = await navigator.mediaDevices.enumerateDevices();
  return devices
    .filter((d) => d.kind === "audioinput")
    .map((d, idx) => ({
      deviceId: d.deviceId,
      label: d.label || `Microphone ${idx + 1}`,
    }));
}

function downsampleTo16k(chunks: Float32Array[], sourceRate: number): Int16Array {
  const totalLen = chunks.reduce((acc, c) => acc + c.length, 0);
  const ratio = sourceRate / 16000;
  const outLen = Math.max(1, Math.floor(totalLen / ratio));
  const out = new Int16Array(outLen);

  // Stream across chunks without duplicating full Float32 buffer
  let srcChunkIdx = 0;
  let srcChunkOffset = 0;
  let globalReadIndex = 0;

  const sampleAt = (targetIndex: number): number => {
    while (srcChunkIdx < chunks.length) {
      const cur = chunks[srcChunkIdx];
      const localIdx = targetIndex - globalReadIndex;
      if (localIdx < cur.length) {
        srcChunkOffset = localIdx;
        return cur[srcChunkOffset];
      }
      globalReadIndex += cur.length;
      srcChunkIdx++;
    }
    return 0;
  };

  for (let i = 0; i < outLen; i++) {
    const srcIdx = Math.min(totalLen - 1, Math.floor(i * ratio));
    const clamped = Math.max(-1, Math.min(1, sampleAt(srcIdx)));
    out[i] = clamped < 0 ? clamped * 0x8000 : clamped * 0x7fff;
  }
  return out;
}

export function encodePcm16kWavBase64(chunks: Float32Array[], sourceRate: number): string {
  const pcm = downsampleTo16k(chunks, sourceRate);
  const dataBytes = pcm.length * 2;
  const buffer = new ArrayBuffer(44 + dataBytes);
  const view = new DataView(buffer);

  const writeStr = (offset: number, s: string) => {
    for (let i = 0; i < s.length; i++) {
      view.setUint8(offset + i, s.charCodeAt(i));
    }
  };

  writeStr(0, "RIFF");
  view.setUint32(4, 36 + dataBytes, true);
  writeStr(8, "WAVE");
  writeStr(12, "fmt ");
  view.setUint32(16, 16, true); // PCM header size
  view.setUint16(20, 1, true); // PCM format
  view.setUint16(22, 1, true); // Mono
  view.setUint32(24, 16000, true); // Sample rate
  view.setUint32(28, 32000, true); // Byte rate = 16000 * 1 * 2
  view.setUint16(32, 2, true); // Block align
  view.setUint16(34, 16, true); // Bits per sample
  writeStr(36, "data");
  view.setUint32(40, dataBytes, true);

  let offset = 44;
  for (let i = 0; i < pcm.length; i++) {
    view.setInt16(offset, pcm[i], true);
    offset += 2;
  }

  const bytes = new Uint8Array(buffer);
  let binary = "";
  const chunk = 0x8000;
  for (let i = 0; i < bytes.length; i += chunk) {
    binary += String.fromCharCode(...bytes.subarray(i, i + chunk));
  }
  return btoa(binary);
}

/** Decode real WAV bytes into normalized amplitude peaks for waveform timeline display. */
export async function extractWaveformPeaksFromDataUrl(
  audioDataUrl: string,
  bars = 90
): Promise<number[]> {
  const clean = audioDataUrl.includes(",") ? audioDataUrl.split(",")[1] : audioDataUrl;
  const bin = atob(clean);
  const bytes = new Uint8Array(bin.length);
  for (let i = 0; i < bin.length; i++) {
    bytes[i] = bin.charCodeAt(i);
  }
  const ctx = new AudioContext();
  try {
    const decoded = await ctx.decodeAudioData(bytes.buffer.slice(0));
    const channel = decoded.getChannelData(0);
    const step = Math.max(1, Math.floor(channel.length / bars));
    const peaks: number[] = [];
    for (let i = 0; i < bars; i++) {
      let max = 0;
      const start = i * step;
      const end = Math.min(channel.length, start + step);
      for (let j = start; j < end; j++) {
        const v = Math.abs(channel[j]);
        if (v > max) max = v;
      }
      peaks.push(max);
    }
    return peaks;
  } finally {
    await ctx.close();
  }
}

export class LocalWavRecorder {
  private stream: MediaStream | null = null;
  private audioCtx: AudioContext | null = null;
  private source: MediaStreamAudioSourceNode | null = null;
  private analyser: AnalyserNode | null = null;
  private processor: ScriptProcessorNode | null = null;
  private chunks: Float32Array[] = [];
  private paused = false;
  private sampleRate = 48000;

  async start(
    deviceId?: string,
    onDisconnect?: () => void
  ): Promise<AnalyserNode> {
    if (!navigator.mediaDevices?.getUserMedia) {
      throw new Error("Microphone recording is unavailable in this environment.");
    }
    this.chunks = [];
    this.paused = false;

    this.stream = await navigator.mediaDevices.getUserMedia({
      audio: deviceId
        ? { deviceId: { exact: deviceId }, echoCancellation: true, noiseSuppression: true }
        : { echoCancellation: true, noiseSuppression: true },
    });

    const track = this.stream.getAudioTracks()[0];
    if (!track) {
      throw new Error("No active audio track found on selected microphone.");
    }
    track.onended = () => {
      if (onDisconnect) onDisconnect();
    };

    this.audioCtx = new AudioContext();
    this.sampleRate = this.audioCtx.sampleRate;
    this.source = this.audioCtx.createMediaStreamSource(this.stream);
    this.analyser = this.audioCtx.createAnalyser();
    this.analyser.fftSize = 256;

    this.processor = this.audioCtx.createScriptProcessor(4096, 1, 1);
    this.processor.onaudioprocess = (ev) => {
      if (this.paused) return;
      const input = ev.inputBuffer.getChannelData(0);
      this.chunks.push(new Float32Array(input));
    };

    this.source.connect(this.analyser);
    this.analyser.connect(this.processor);
    this.processor.connect(this.audioCtx.destination);
    return this.analyser;
  }

  pause() {
    this.paused = true;
  }

  resume() {
    this.paused = false;
  }

  snapshotWavBase64(): string | null {
    if (this.chunks.length === 0) return null;
    return encodePcm16kWavBase64(this.chunks, this.sampleRate);
  }

  async stopAndExportWavBase64(): Promise<string> {
    const wavB64 = encodePcm16kWavBase64(this.chunks, this.sampleRate);
    await this.cleanup();
    return wavB64;
  }

  async cleanup() {
    try {
      this.processor?.disconnect();
      this.analyser?.disconnect();
      this.source?.disconnect();
      this.stream?.getTracks().forEach((t) => t.stop());
      if (this.audioCtx && this.audioCtx.state !== "closed") {
        await this.audioCtx.close();
      }
    } finally {
      this.processor = null;
      this.analyser = null;
      this.source = null;
      this.stream = null;
      this.audioCtx = null;
      this.chunks = [];
    }
  }
}
