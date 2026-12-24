use crate::notes_engine::{now_iso, resolve_inside_dir, save_note_record, NoteRecord};
use base64::{engine::general_purpose::STANDARD as B64, Engine as _};
use chrono::Utc;
use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread;
use std::time::Duration;
use uuid::Uuid;

const MAX_AUDIO_BYTES: usize = 250 * 1024 * 1024; // 250 MB safety cap

#[derive(Debug, Clone)]
pub struct AudioDirs {
    pub root: PathBuf,
    pub recordings: PathBuf,
    pub processed: PathBuf,
    pub temp: PathBuf,
}

impl AudioDirs {
    pub fn from_base(base_dir: &Path) -> Result<Self, String> {
        let root = base_dir.join("audio");
        let dirs = Self {
            recordings: root.join("recordings"),
            processed: root.join("processed"),
            temp: root.join("temp"),
            root,
        };
        for d in [&dirs.recordings, &dirs.processed, &dirs.temp] {
            fs::create_dir_all(d).map_err(|e| format!("Failed creating audio dir: {e}"))?;
        }
        Ok(dirs)
    }

    pub fn cleanup_temp(&self) {
        if let Ok(entries) = fs::read_dir(&self.temp) {
            for e in entries.flatten() {
                let p = e.path();
                if p.is_file() {
                    let _ = fs::remove_file(p);
                } else if p.is_dir() {
                    let _ = fs::remove_dir_all(p);
                }
            }
        }
    }
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct RecordingRecord {
    pub id: String,
    pub title: String,
    pub file_path: String,
    pub audio_format: String,
    pub sample_rate: i64,
    pub channels: i64,
    pub duration_ms: i64,
    pub file_size: i64,
    pub created_at: String,
    pub updated_at: String,
    pub deleted_at: Option<String>,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct TranscriptionJobRecord {
    pub id: String,
    pub recording_id: String,
    pub model_name: String,
    pub language: String,
    pub status: String,
    pub error_message: Option<String>,
    pub started_at: String,
    pub completed_at: Option<String>,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct TranscriptSegmentRecord {
    pub id: String,
    pub recording_id: String,
    pub job_id: Option<String>,
    pub start_ms: i64,
    pub end_ms: i64,
    pub original_text: String,
    pub corrected_text: String,
    pub language: String,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct RecordingDetail {
    pub recording: RecordingRecord,
    pub segments: Vec<TranscriptSegmentRecord>,
    pub jobs: Vec<TranscriptionJobRecord>,
    pub linked_note_ids: Vec<String>,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct WhisperModelInfo {
    pub name: String,
    pub path: String,
    pub size_mb: u64,
    pub multilingual: bool,
    pub recommended_for_8gb: bool,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct TranscriptSearchHit {
    pub segment_id: String,
    pub recording_id: String,
    pub recording_title: String,
    pub start_ms: i64,
    pub snippet: String,
    pub score: f64,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct TranscriptionStatusSnapshot {
    pub running: bool,
    pub active_recording_id: Option<String>,
    pub active_job_id: Option<String>,
    pub last_error: Option<String>,
}

#[derive(Debug, Clone)]
pub struct WavMetadata {
    pub sample_rate: i64,
    pub channels: i64,
    pub duration_ms: i64,
}

pub fn parse_wav_metadata(bytes: &[u8]) -> Result<WavMetadata, String> {
    if bytes.len() < 44 || &bytes[0..4] != b"RIFF" || &bytes[8..12] != b"WAVE" {
        return Err("Invalid WAV audio file (missing RIFF/WAVE header)".to_string());
    }
    let mut offset = 12usize;
    let mut channels = 1i64;
    let mut sample_rate = 16000i64;
    let mut byte_rate = 32000i64;
    let mut data_size = 0i64;
    let mut found_fmt = false;

    while offset + 8 <= bytes.len() {
        let chunk_id = &bytes[offset..offset + 4];
        let chunk_size = u32::from_le_bytes([
            bytes[offset + 4],
            bytes[offset + 5],
            bytes[offset + 6],
            bytes[offset + 7],
        ]) as usize;
        let payload_start = offset + 8;
        let payload_end = payload_start.saturating_add(chunk_size).min(bytes.len());

        if chunk_id == b"fmt " && payload_end - payload_start >= 16 {
            found_fmt = true;
            channels = u16::from_le_bytes([bytes[payload_start + 2], bytes[payload_start + 3]]) as i64;
            sample_rate = u32::from_le_bytes([
                bytes[payload_start + 4],
                bytes[payload_start + 5],
                bytes[payload_start + 6],
                bytes[payload_start + 7],
            ]) as i64;
            byte_rate = u32::from_le_bytes([
                bytes[payload_start + 8],
                bytes[payload_start + 9],
                bytes[payload_start + 10],
                bytes[payload_start + 11],
            ]) as i64;
        } else if chunk_id == b"data" {
            data_size = (payload_end - payload_start) as i64;
        }

        let step = chunk_size + (chunk_size % 2);
        offset = payload_start.saturating_add(step);
        if chunk_size == 0 && offset <= payload_start {
            break;
        }
    }

    if !found_fmt || byte_rate <= 0 {
        return Err("Corrupted WAV header (missing fmt chunk)".to_string());
    }
    let duration_ms = ((data_size as f64 / byte_rate as f64) * 1000.0).round() as i64;
    Ok(WavMetadata {
        sample_rate,
        channels,
        duration_ms: duration_ms.max(0),
    })
}

pub fn save_recording_wav(
    conn: &Connection,
    dirs: &AudioDirs,
    title: Option<&str>,
    wav_base64: &str,
    fallback_duration_ms: Option<i64>,
) -> Result<RecordingDetail, String> {
    let raw_b64 = wav_base64.split(',').next_back().unwrap_or(wav_base64);
    let bytes = B64
        .decode(raw_b64.trim())
        .map_err(|e| format!("Invalid audio base64 payload: {e}"))?;
    if bytes.is_empty() || bytes.len() > MAX_AUDIO_BYTES {
        return Err("Recording is empty or exceeds 250 MB limit".to_string());
    }

    let wav_meta = parse_wav_metadata(&bytes)?;
    let duration_ms = if wav_meta.duration_ms > 0 {
        wav_meta.duration_ms
    } else {
        fallback_duration_ms.unwrap_or(0).max(0)
    };

    let rec_id = Uuid::new_v4().to_string();
    let short_id = &rec_id[..8];
    let stamp = Utc::now().format("%Y%m%d_%H%M%S").to_string();
    let rel_path = format!("recordings/rec_{stamp}_{short_id}.wav");
    let abs_path = resolve_inside_dir(&dirs.root, Path::new(&rel_path))?;
    if abs_path.exists() {
        return Err("Recording filename collision; retry save".to_string());
    }

    fs::write(&abs_path, &bytes).map_err(|e| format!("Failed saving WAV recording: {e}"))?;

    let clean_title = title
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(|s| s.chars().take(180).collect::<String>())
        .unwrap_or_else(|| format!("Voice Note {}", Utc::now().format("%Y-%m-%d %H:%M")));

    let now = now_iso();
    conn.execute(
        "INSERT INTO recordings
         (id, title, file_path, audio_format, sample_rate, channels, duration_ms, file_size, created_at, updated_at, deleted_at)
         VALUES (?1, ?2, ?3, 'wav', ?4, ?5, ?6, ?7, ?8, ?8, NULL)",
        params![
            rec_id,
            clean_title,
            rel_path,
            wav_meta.sample_rate,
            wav_meta.channels,
            duration_ms,
            bytes.len() as i64,
            now
        ],
    )
    .map_err(|e| format!("Failed saving recording record: {e}"))?;

    get_recording_detail(conn, &rec_id)
}

pub fn list_recordings(conn: &Connection) -> Result<Vec<RecordingRecord>, String> {
    let mut stmt = conn
        .prepare(
            "SELECT id, title, file_path, audio_format, sample_rate, channels, duration_ms, file_size, created_at, updated_at, deleted_at
             FROM recordings
             WHERE deleted_at IS NULL
             ORDER BY updated_at DESC
             LIMIT 100",
        )
        .map_err(|e| format!("Failed listing recordings: {e}"))?;
    let rows = stmt
        .query_map([], |r| {
            Ok(RecordingRecord {
                id: r.get(0)?,
                title: r.get(1)?,
                file_path: r.get(2)?,
                audio_format: r.get(3)?,
                sample_rate: r.get(4)?,
                channels: r.get(5)?,
                duration_ms: r.get(6)?,
                file_size: r.get(7)?,
                created_at: r.get(8)?,
                updated_at: r.get(9)?,
                deleted_at: r.get(10)?,
            })
        })
        .map_err(|e| format!("Recordings query failed: {e}"))?;
    Ok(rows.filter_map(Result::ok).collect())
}

pub fn get_recording_detail(conn: &Connection, recording_id: &str) -> Result<RecordingDetail, String> {
    let recording = conn
        .query_row(
            "SELECT id, title, file_path, audio_format, sample_rate, channels, duration_ms, file_size, created_at, updated_at, deleted_at
             FROM recordings WHERE id = ?1 AND deleted_at IS NULL",
            params![recording_id.trim()],
            |r| {
                Ok(RecordingRecord {
                    id: r.get(0)?,
                    title: r.get(1)?,
                    file_path: r.get(2)?,
                    audio_format: r.get(3)?,
                    sample_rate: r.get(4)?,
                    channels: r.get(5)?,
                    duration_ms: r.get(6)?,
                    file_size: r.get(7)?,
                    created_at: r.get(8)?,
                    updated_at: r.get(9)?,
                    deleted_at: r.get(10)?,
                })
            },
        )
        .optional()
        .map_err(|e| format!("Recording lookup failed: {e}"))?
        .ok_or_else(|| "Recording not found".to_string())?;

    let mut seg_stmt = conn
        .prepare(
            "SELECT id, recording_id, job_id, start_ms, end_ms, original_text, corrected_text, language, created_at, updated_at
             FROM transcript_segments
             WHERE recording_id = ?1
             ORDER BY start_ms ASC",
        )
        .map_err(|e| format!("Segments query failed: {e}"))?;
    let segments: Vec<TranscriptSegmentRecord> = seg_stmt
        .query_map(params![recording.id], |r| {
            Ok(TranscriptSegmentRecord {
                id: r.get(0)?,
                recording_id: r.get(1)?,
                job_id: r.get(2)?,
                start_ms: r.get(3)?,
                end_ms: r.get(4)?,
                original_text: r.get(5)?,
                corrected_text: r.get(6)?,
                language: r.get(7)?,
                created_at: r.get(8)?,
                updated_at: r.get(9)?,
            })
        })
        .map_err(|e| format!("Segments map failed: {e}"))?
        .filter_map(Result::ok)
        .collect();

    let mut job_stmt = conn
        .prepare(
            "SELECT id, recording_id, model_name, language, status, error_message, started_at, completed_at
             FROM transcription_jobs
             WHERE recording_id = ?1
             ORDER BY started_at DESC
             LIMIT 10",
        )
        .map_err(|e| format!("Jobs query failed: {e}"))?;
    let jobs: Vec<TranscriptionJobRecord> = job_stmt
        .query_map(params![recording.id], |r| {
            Ok(TranscriptionJobRecord {
                id: r.get(0)?,
                recording_id: r.get(1)?,
                model_name: r.get(2)?,
                language: r.get(3)?,
                status: r.get(4)?,
                error_message: r.get(5)?,
                started_at: r.get(6)?,
                completed_at: r.get(7)?,
            })
        })
        .map_err(|e| format!("Jobs map failed: {e}"))?
        .filter_map(Result::ok)
        .collect();

    let mut link_stmt = conn
        .prepare("SELECT note_id FROM note_recordings WHERE recording_id = ?1")
        .map_err(|e| format!("Note links query failed: {e}"))?;
    let linked_note_ids: Vec<String> = link_stmt
        .query_map(params![recording.id], |r| r.get(0))
        .map_err(|e| format!("Note links map failed: {e}"))?
        .filter_map(Result::ok)
        .collect();

    Ok(RecordingDetail {
        recording,
        segments,
        jobs,
        linked_note_ids,
    })
}

pub fn rename_recording(
    conn: &Connection,
    recording_id: &str,
    new_title: &str,
) -> Result<RecordingRecord, String> {
    let clean = new_title.trim();
    if clean.is_empty() {
        return Err("Recording title cannot be empty".to_string());
    }
    let changed = conn
        .execute(
            "UPDATE recordings SET title = ?1, updated_at = ?2 WHERE id = ?3 AND deleted_at IS NULL",
            params![clean.chars().take(180).collect::<String>(), now_iso(), recording_id.trim()],
        )
        .map_err(|e| format!("Failed renaming recording: {e}"))?;
    if changed == 0 {
        return Err("Recording not found".to_string());
    }
    Ok(get_recording_detail(conn, recording_id)?.recording)
}

pub fn delete_recording(
    conn: &Connection,
    recording_id: &str,
    confirm_delete: bool,
) -> Result<(), String> {
    if !confirm_delete {
        return Err("Deleting a recording requires explicit user confirmation".to_string());
    }
    let changed = conn
        .execute(
            "UPDATE recordings SET deleted_at = ?1 WHERE id = ?2 AND deleted_at IS NULL",
            params![now_iso(), recording_id.trim()],
        )
        .map_err(|e| format!("Failed deleting recording: {e}"))?;
    if changed == 0 {
        return Err("Recording not found".to_string());
    }
    Ok(())
}

pub fn read_recording_data_url(
    conn: &Connection,
    dirs: &AudioDirs,
    recording_id: &str,
) -> Result<String, String> {
    let detail = get_recording_detail(conn, recording_id)?;
    let abs = resolve_inside_dir(&dirs.root, Path::new(&detail.recording.file_path))?;
    if !abs.is_file() {
        return Err("Audio recording file missing on disk".to_string());
    }
    let bytes = fs::read(&abs).map_err(|e| format!("Failed reading audio file: {e}"))?;
    Ok(format!("data:audio/wav;base64,{}", B64.encode(bytes)))
}

pub fn get_available_whisper_models(models_dir: &Path) -> Vec<WhisperModelInfo> {
    let mut found = Vec::new();
    let mut search_dirs = vec![models_dir.to_path_buf(), models_dir.join("whisper")];
    if let Ok(custom) = std::env::var("ORBYNOTES_WHISPER_MODEL") {
        let p = PathBuf::from(custom.trim());
        if p.is_file() {
            if let Some(parent) = p.parent() {
                search_dirs.push(parent.to_path_buf());
            }
        }
    }

    let mut seen_paths = std::collections::HashSet::new();
    for dir in search_dirs {
        if let Ok(entries) = fs::read_dir(&dir) {
            for e in entries.flatten() {
                let p = e.path();
                if !p.is_file() {
                    continue;
                }
                let name = p
                    .file_name()
                    .and_then(|s| s.to_str())
                    .unwrap_or("")
                    .to_string();
                if !name.ends_with(".bin") || !name.starts_with("ggml-") {
                    continue;
                }
                let path_str = p.to_string_lossy().to_string();
                if !seen_paths.insert(path_str.clone()) {
                    continue;
                }
                let size_mb = fs::metadata(&p).map(|m| m.len() / (1024 * 1024)).unwrap_or(0);
                let multilingual = !name.contains(".en.");
                let recommended_for_8gb = name == "ggml-tiny.bin";
                found.push(WhisperModelInfo {
                    name,
                    path: path_str,
                    size_mb,
                    multilingual,
                    recommended_for_8gb,
                });
            }
        }
    }
    found.sort_by(|a, b| b.recommended_for_8gb.cmp(&a.recommended_for_8gb).then(a.name.cmp(&b.name)));
    found
}

fn resolve_whisper_model(models_dir: &Path, requested_model: Option<&str>) -> Result<WhisperModelInfo, String> {
    let models = get_available_whisper_models(models_dir);
    let multilingual_models: Vec<WhisperModelInfo> =
        models.into_iter().filter(|m| m.multilingual).collect();
    if multilingual_models.is_empty() {
        return Err("No multilingual Whisper model found (e.g. ggml-tiny.bin or ggml-base.bin). English-only *.en.bin models cannot transcribe Hindi.".to_string());
    }
    if let Some(req) = requested_model.map(str::trim).filter(|s| !s.is_empty()) {
        if let Some(m) = multilingual_models.into_iter().find(|m| m.name == req || m.path == req) {
            return Ok(m);
        }
        return Err(format!("Requested multilingual Whisper model '{req}' not found."));
    }
    Ok(multilingual_models.into_iter().next().unwrap())
}

pub fn has_user_edited_segments(conn: &Connection, recording_id: &str) -> bool {
    let count: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM transcript_segments WHERE recording_id = ?1 AND corrected_text != original_text AND TRIM(corrected_text) != ''",
            params![recording_id.trim()],
            |r| r.get(0),
        )
        .unwrap_or(0);
    count > 0
}

pub fn parse_whisper_json_segments(json_str: &str) -> Result<Vec<(i64, i64, String)>, String> {
    let parsed: serde_json::Value =
        serde_json::from_str(json_str).map_err(|e| format!("Invalid whisper JSON output: {e}"))?;
    let items = parsed["transcription"]
        .as_array()
        .ok_or_else(|| "Whisper JSON missing 'transcription' array".to_string())?;
    let mut out = Vec::new();
    for item in items {
        let start_ms = item["offsets"]["from"].as_i64().unwrap_or(0).max(0);
        let end_ms = item["offsets"]["to"].as_i64().unwrap_or(start_ms).max(start_ms);
        let text = item["text"].as_str().unwrap_or("").trim().to_string();
        if !text.is_empty() {
            out.push((start_ms, end_ms, text));
        }
    }
    Ok(out)
}

pub fn run_whisper_transcription(
    conn: &Connection,
    dirs: &AudioDirs,
    models_dir: &Path,
    whisper_exe: &str,
    recording_id: &str,
    language: &str,
    model_name: Option<&str>,
    confirm_replace_edits: bool,
    cancel_flag: &AtomicBool,
) -> Result<RecordingDetail, String> {
    let valid_lang = match language.trim() {
        "hi" => "hi",
        "en" => "en",
        "auto" | "hi+en" | "en+hi" => "auto",
        other => return Err(format!("Unsupported language '{other}'. Use hi, en, or auto.")),
    };

    if has_user_edited_segments(conn, recording_id) && !confirm_replace_edits {
        return Err("EDITS_CONFIRMATION_REQUIRED: This recording already has manually edited transcript segments. Confirm before replacing them.".to_string());
    }

    let detail = get_recording_detail(conn, recording_id)?;
    let wav_abs = resolve_inside_dir(&dirs.root, Path::new(&detail.recording.file_path))?;
    if !wav_abs.is_file() {
        return Err("Audio recording file missing on disk".to_string());
    }
    let model = resolve_whisper_model(models_dir, model_name)?;

    let job_id = Uuid::new_v4().to_string();
    let started_at = now_iso();
    conn.execute(
        "INSERT INTO transcription_jobs (id, recording_id, model_name, language, status, error_message, started_at, completed_at)
         VALUES (?1, ?2, ?3, ?4, 'running', NULL, ?5, NULL)",
        params![job_id, recording_id, model.name, valid_lang, started_at],
    )
    .map_err(|e| format!("Failed creating transcription job: {e}"))?;

    let out_prefix = dirs.temp.join(format!("whisper_out_{job_id}"));
    let json_path = PathBuf::from(format!("{}.json", out_prefix.display()));

    let mut child = Command::new(whisper_exe)
        .arg("-m")
        .arg(&model.path)
        .arg("-f")
        .arg(&wav_abs)
        .arg("-l")
        .arg(valid_lang)
        .arg("-oj")
        .arg("-of")
        .arg(&out_prefix)
        .spawn()
        .map_err(|e| {
            let _ = conn.execute(
                "UPDATE transcription_jobs SET status = 'error', error_message = ?1, completed_at = ?2 WHERE id = ?3",
                params![format!("Spawn error: {e}"), now_iso(), job_id],
            );
            format!("Failed starting whisper-cli: {e}")
        })?;

    loop {
        if cancel_flag.load(Ordering::SeqCst) {
            let _ = child.kill();
            let _ = child.wait();
            let _ = fs::remove_file(&json_path);
            let _ = conn.execute(
                "UPDATE transcription_jobs SET status = 'cancelled', error_message = 'Cancelled by user', completed_at = ?1 WHERE id = ?2",
                params![now_iso(), job_id],
            );
            return Err("Transcription cancelled by user.".to_string());
        }
        match child.try_wait() {
            Ok(Some(status)) => {
                if !status.success() {
                    let _ = fs::remove_file(&json_path);
                    let err_msg = format!("whisper-cli exited with status {status}");
                    let _ = conn.execute(
                        "UPDATE transcription_jobs SET status = 'error', error_message = ?1, completed_at = ?2 WHERE id = ?3",
                        params![err_msg, now_iso(), job_id],
                    );
                    return Err(err_msg);
                }
                break;
            }
            Ok(None) => thread::sleep(Duration::from_millis(120)),
            Err(e) => {
                let _ = fs::remove_file(&json_path);
                let _ = conn.execute(
                    "UPDATE transcription_jobs SET status = 'error', error_message = ?1, completed_at = ?2 WHERE id = ?3",
                    params![format!("Wait error: {e}"), now_iso(), job_id],
                );
                return Err(format!("Failed monitoring whisper-cli: {e}"));
            }
        }
    }

    let json_raw = fs::read_to_string(&json_path).map_err(|e| {
        let _ = conn.execute(
            "UPDATE transcription_jobs SET status = 'error', error_message = ?1, completed_at = ?2 WHERE id = ?3",
            params![format!("Missing JSON output: {e}"), now_iso(), job_id],
        );
        format!("Whisper JSON output file missing: {e}")
    })?;
    let _ = fs::remove_file(&json_path);

    let parsed_segments = parse_whisper_json_segments(&json_raw)?;
    let now = now_iso();
    conn.execute(
        "DELETE FROM transcript_segments WHERE recording_id = ?1",
        params![recording_id],
    )
    .map_err(|e| format!("Failed clearing old segments: {e}"))?;

    for (start_ms, end_ms, text) in parsed_segments {
        conn.execute(
            "INSERT INTO transcript_segments
             (id, recording_id, job_id, start_ms, end_ms, original_text, corrected_text, language, created_at, updated_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?6, ?7, ?8, ?8)",
            params![
                Uuid::new_v4().to_string(),
                recording_id,
                job_id,
                start_ms,
                end_ms,
                text,
                valid_lang,
                now
            ],
        )
        .map_err(|e| format!("Failed inserting transcript segment: {e}"))?;
    }

    conn.execute(
        "UPDATE transcription_jobs SET status = 'completed', completed_at = ?1 WHERE id = ?2",
        params![now_iso(), job_id],
    )
    .map_err(|e| format!("Failed completing transcription job: {e}"))?;

    get_recording_detail(conn, recording_id)
}

pub fn update_transcript_segment(
    conn: &Connection,
    segment_id: &str,
    corrected_text: &str,
) -> Result<(), String> {
    let changed = conn
        .execute(
            "UPDATE transcript_segments SET corrected_text = ?1, updated_at = ?2 WHERE id = ?3",
            params![corrected_text, now_iso(), segment_id.trim()],
        )
        .map_err(|e| format!("Failed updating transcript segment: {e}"))?;
    if changed == 0 {
        return Err("Transcript segment not found".to_string());
    }
    Ok(())
}

pub fn merge_transcript_segments(
    conn: &Connection,
    recording_id: &str,
    first_id: &str,
    second_id: &str,
) -> Result<RecordingDetail, String> {
    let detail = get_recording_detail(conn, recording_id)?;
    let first = detail
        .segments
        .iter()
        .find(|s| s.id == first_id)
        .ok_or_else(|| "First segment not found".to_string())?;
    let second = detail
        .segments
        .iter()
        .find(|s| s.id == second_id)
        .ok_or_else(|| "Second segment not found".to_string())?;

    let merged_orig = format!("{} {}", first.original_text.trim(), second.original_text.trim()).trim().to_string();
    let merged_corr = format!("{} {}", first.corrected_text.trim(), second.corrected_text.trim()).trim().to_string();
    let start_ms = first.start_ms.min(second.start_ms);
    let end_ms = first.end_ms.max(second.end_ms);

    conn.execute(
        "UPDATE transcript_segments SET start_ms = ?1, end_ms = ?2, original_text = ?3, corrected_text = ?4, updated_at = ?5 WHERE id = ?6",
        params![start_ms, end_ms, merged_orig, merged_corr, now_iso(), first.id],
    )
    .map_err(|e| format!("Failed updating merged segment: {e}"))?;
    conn.execute(
        "DELETE FROM transcript_segments WHERE id = ?1",
        params![second.id],
    )
    .map_err(|e| format!("Failed removing second merged segment: {e}"))?;

    get_recording_detail(conn, recording_id)
}

pub fn split_transcript_segment(
    conn: &Connection,
    segment_id: &str,
    split_char_index: usize,
) -> Result<RecordingDetail, String> {
    let seg: TranscriptSegmentRecord = conn
        .query_row(
            "SELECT id, recording_id, job_id, start_ms, end_ms, original_text, corrected_text, language, created_at, updated_at
             FROM transcript_segments WHERE id = ?1",
            params![segment_id.trim()],
            |r| {
                Ok(TranscriptSegmentRecord {
                    id: r.get(0)?,
                    recording_id: r.get(1)?,
                    job_id: r.get(2)?,
                    start_ms: r.get(3)?,
                    end_ms: r.get(4)?,
                    original_text: r.get(5)?,
                    corrected_text: r.get(6)?,
                    language: r.get(7)?,
                    created_at: r.get(8)?,
                    updated_at: r.get(9)?,
                })
            },
        )
        .optional()
        .map_err(|e| format!("Segment lookup failed: {e}"))?
        .ok_or_else(|| "Segment not found".to_string())?;

    let text = if seg.corrected_text.trim().is_empty() {
        seg.original_text.clone()
    } else {
        seg.corrected_text.clone()
    };
    let chars: Vec<char> = text.chars().collect();
    if chars.len() < 2 || split_char_index == 0 || split_char_index >= chars.len() {
        return Err("Split position must be inside the segment text".to_string());
    }

    let left_text: String = chars[..split_char_index].iter().collect::<String>().trim().to_string();
    let right_text: String = chars[split_char_index..].iter().collect::<String>().trim().to_string();
    if left_text.is_empty() || right_text.is_empty() {
        return Err("Both split halves must contain text".to_string());
    }

    let ratio = split_char_index as f64 / chars.len() as f64;
    let mid_ms = seg.start_ms + ((seg.end_ms - seg.start_ms) as f64 * ratio).round() as i64;
    let now = now_iso();

    conn.execute(
        "UPDATE transcript_segments SET end_ms = ?1, corrected_text = ?2, updated_at = ?3 WHERE id = ?4",
        params![mid_ms, left_text, now, seg.id],
    )
    .map_err(|e| format!("Failed updating first split segment: {e}"))?;

    conn.execute(
        "INSERT INTO transcript_segments
         (id, recording_id, job_id, start_ms, end_ms, original_text, corrected_text, language, created_at, updated_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?6, ?7, ?8, ?8)",
        params![
            Uuid::new_v4().to_string(),
            seg.recording_id,
            seg.job_id,
            mid_ms,
            seg.end_ms,
            right_text,
            seg.language,
            now
        ],
    )
    .map_err(|e| format!("Failed inserting second split segment: {e}"))?;

    get_recording_detail(conn, &seg.recording_id)
}

pub fn format_timestamp_mmss(ms: i64) -> String {
    let total_secs = (ms.max(0)) / 1000;
    let mins = total_secs / 60;
    let secs = total_secs % 60;
    format!("{mins:02}:{secs:02}")
}

pub fn format_transcript_markdown(
    detail: &RecordingDetail,
    summary_draft: Option<&str>,
) -> String {
    let rec = &detail.recording;
    let lang = detail
        .segments
        .first()
        .map(|s| s.language.as_str())
        .unwrap_or("auto");
    let duration_str = format_timestamp_mmss(rec.duration_ms);
    let summary_section = summary_draft
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or("_No AI summary generated._");

    let transcript_lines: Vec<String> = detail
        .segments
        .iter()
        .map(|s| {
            let txt = if s.corrected_text.trim().is_empty() {
                s.original_text.trim()
            } else {
                s.corrected_text.trim()
            };
            format!("[{}] {}", format_timestamp_mmss(s.start_ms), txt)
        })
        .collect();

    format!(
        "# {}\n\n## Recording Information\n- Date: {}\n- Duration: {}\n- Language: {}\n\n## Summary\n\n{}\n\n## Transcript\n\n{}\n",
        rec.title,
        rec.created_at,
        duration_str,
        lang,
        summary_section,
        if transcript_lines.is_empty() {
            "_No transcript segments yet._".to_string()
        } else {
            transcript_lines.join("\n\n")
        }
    )
}

pub fn link_recording_to_note(
    conn: &Connection,
    note_id: &str,
    recording_id: &str,
) -> Result<(), String> {
    conn.execute(
        "INSERT OR IGNORE INTO note_recordings (note_id, recording_id, created_at) VALUES (?1, ?2, ?3)",
        params![note_id.trim(), recording_id.trim(), now_iso()],
    )
    .map_err(|e| format!("Failed linking note and recording: {e}"))?;
    Ok(())
}

pub fn save_transcript_as_note(
    conn: &Connection,
    vault_dir: &Path,
    recording_id: &str,
    note_title: Option<&str>,
    summary_draft: Option<&str>,
) -> Result<NoteRecord, String> {
    let detail = get_recording_detail(conn, recording_id)?;
    let markdown = format_transcript_markdown(&detail, summary_draft);
    let title = note_title
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or(&detail.recording.title);

    let saved = save_note_record(
        conn,
        vault_dir,
        None,
        title,
        &markdown,
        None,
        Some(vec!["voice-note".to_string()]),
        None,
        false,
    )?;
    link_recording_to_note(conn, &saved.note.id, recording_id)?;
    Ok(saved.note)
}

pub fn append_transcript_to_note(
    conn: &Connection,
    vault_dir: &Path,
    recording_id: &str,
    note_id: &str,
    summary_draft: Option<&str>,
    confirm_append: bool,
) -> Result<NoteRecord, String> {
    if !confirm_append {
        return Err("APPEND_CONFIRMATION_REQUIRED: Confirm before appending transcript to an existing note.".to_string());
    }
    let detail = get_recording_detail(conn, recording_id)?;
    let existing = crate::notes_engine::get_note_by_id(conn, note_id)?;
    let markdown = format_transcript_markdown(&detail, summary_draft);
    let combined = format!("{}\n\n---\n\n{}", existing.content.trim_end(), markdown);

    let saved = save_note_record(
        conn,
        vault_dir,
        Some(&existing.id),
        &existing.title,
        &combined,
        existing.folder_id.as_deref(),
        Some(existing.tags),
        None,
        true,
    )?;
    link_recording_to_note(conn, &saved.note.id, recording_id)?;
    Ok(saved.note)
}

pub fn search_transcripts(
    conn: &Connection,
    raw_query: &str,
    limit: i64,
) -> Result<Vec<TranscriptSearchHit>, String> {
    let trimmed = raw_query.trim();
    if trimmed.is_empty() {
        return Ok(Vec::new());
    }
    let tokens: Vec<String> = trimmed
        .split(|c: char| !c.is_alphanumeric() && c != '_')
        .filter(|s| !s.is_empty())
        .map(|s| format!("\"{s}\"*"))
        .collect();
    if tokens.is_empty() {
        return Ok(Vec::new());
    }
    let fts_expr = tokens.join(" AND ");

    let mut stmt = conn
        .prepare(
            "SELECT transcript_fts.segment_id, transcript_fts.recording_id, r.title,
                    CAST(transcript_fts.start_ms AS INTEGER),
                    snippet(transcript_fts, 4, '<mark>', '</mark>', '...', 24) AS snip,
                    bm25(transcript_fts, 0.0, 0.0, 0.0, 2.0, 1.0) AS rank_score
             FROM transcript_fts
             JOIN recordings r ON r.id = transcript_fts.recording_id
             WHERE transcript_fts MATCH ?1 AND r.deleted_at IS NULL
             ORDER BY rank_score
             LIMIT ?2",
        )
        .map_err(|e| format!("Transcript FTS5 prepare failed: {e}"))?;

    let rows = stmt
        .query_map(params![fts_expr, limit.clamp(1, 100)], |r| {
            let rank: f64 = r.get(5).unwrap_or(0.0);
            Ok(TranscriptSearchHit {
                segment_id: r.get(0)?,
                recording_id: r.get(1)?,
                recording_title: r.get(2)?,
                start_ms: r.get(3)?,
                snippet: r.get::<_, String>(4).unwrap_or_default(),
                score: 1.0 / (1.0 + rank.abs()),
            })
        })
        .map_err(|e| format!("Transcript FTS5 search failed: {e}"))?;

    Ok(rows.filter_map(Result::ok).collect())
}
