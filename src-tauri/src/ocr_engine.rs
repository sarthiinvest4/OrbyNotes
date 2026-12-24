use serde::Serialize;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Instant;

#[derive(Debug, Serialize, Clone)]
pub struct OcrStatus {
    pub available: bool,
    pub executable_path: Option<String>,
    pub version: Option<String>,
    pub eng_available: bool,
    pub hin_available: bool,
    pub languages: Vec<String>,
    pub handwriting_status: String,
    pub error: Option<String>,
    pub install_instructions: String,
}

#[derive(Debug, Serialize, Clone)]
pub struct OcrExtractionResult {
    pub extracted_text: String,
    pub confidence: Option<f64>,
    pub word_count: usize,
    pub language: String,
    pub processing_time_ms: u128,
    pub status: String,
    pub warning: Option<String>,
}

fn find_tesseract_bin() -> Option<PathBuf> {
    if let Ok(custom) = std::env::var("ORBYNOTES_TESSERACT_BIN") {
        let p = PathBuf::from(custom.trim());
        if p.is_file() {
            return Some(p);
        }
    }
    if cfg!(windows) {
        for candidate in &[
            r"C:\Program Files\Tesseract-OCR\tesseract.exe",
            r"C:\Program Files (x86)\Tesseract-OCR\tesseract.exe",
        ] {
            let p = PathBuf::from(candidate);
            if p.is_file() {
                return Some(p);
            }
        }
    }
    let checker = if cfg!(windows) { "where" } else { "which" };
    if let Ok(out) = Command::new(checker).arg("tesseract").output() {
        if out.status.success() {
            if let Some(first) = String::from_utf8_lossy(&out.stdout).lines().next() {
                let p = PathBuf::from(first.trim());
                if p.is_file() {
                    return Some(p);
                }
            }
        }
    }
    None
}

pub fn detect_ocr_status() -> OcrStatus {
    let install_instructions = "Install Tesseract OCR (`winget install UB-Mannheim.TesseractOCR`) with English (`eng`) and Hindi (`hin`) traineddata packs.".to_string();
    let handwriting_status =
        "Experimental / Not enabled: Tesseract targets printed text; no local 8GB-RAM handwriting model is installed. Manual correction is available.".to_string();

    let Some(exe) = find_tesseract_bin() else {
        return OcrStatus {
            available: false,
            executable_path: None,
            version: None,
            eng_available: false,
            hin_available: false,
            languages: vec![],
            handwriting_status,
            error: Some("Tesseract executable not found on PATH or standard Windows location.".to_string()),
            install_instructions,
        };
    };

    let version = Command::new(&exe)
        .arg("--version")
        .output()
        .ok()
        .and_then(|o| {
            if o.status.success() {
                String::from_utf8_lossy(&o.stdout)
                    .lines()
                    .next()
                    .map(|l| l.trim().to_string())
            } else {
                None
            }
        });

    let languages: Vec<String> = match Command::new(&exe).arg("--list-langs").output() {
        Ok(o) if o.status.success() => String::from_utf8_lossy(&o.stdout)
            .lines()
            .skip(1)
            .map(|l| l.trim().to_string())
            .filter(|l| !l.is_empty())
            .collect(),
        _ => vec![],
    };

    let eng_ok = languages.iter().any(|l| l == "eng");
    let hin_ok = languages.iter().any(|l| l == "hin");
    let available = eng_ok || hin_ok;
    let error = if eng_ok && hin_ok {
        None
    } else {
        Some(format!(
            "Missing Tesseract language pack(s): {}{}",
            if !eng_ok { "eng " } else { "" },
            if !hin_ok { "hin" } else { "" }
        ))
    };

    OcrStatus {
        available,
        executable_path: Some(exe.to_string_lossy().to_string()),
        version,
        eng_available: eng_ok,
        hin_available: hin_ok,
        languages,
        handwriting_status,
        error,
        install_instructions,
    }
}

pub fn validate_ocr_language(lang: &str, status: &OcrStatus) -> Result<String, String> {
    let clean = match lang.trim() {
        "eng" => "eng",
        "hin" => "hin",
        "eng+hin" | "hin+eng" => "eng+hin",
        other => return Err(format!("Unsupported OCR language '{other}'. Use eng, hin, or eng+hin.")),
    };
    if clean.contains("eng") && !status.eng_available {
        return Err("English OCR pack (eng.traineddata) is not installed.".to_string());
    }
    if clean.contains("hin") && !status.hin_available {
        return Err("Hindi OCR pack (hin.traineddata) is not installed.".to_string());
    }
    Ok(clean.to_string())
}

pub fn extract_text_tsv(
    image_path: &Path,
    language: &str,
    psm: u8,
) -> Result<OcrExtractionResult, String> {
    let status = detect_ocr_status();
    let exe = status
        .executable_path
        .clone()
        .ok_or_else(|| status.error.clone().unwrap_or_else(|| "Tesseract unavailable".to_string()))?;
    let valid_lang = validate_ocr_language(language, &status)?;
    let safe_psm = match psm {
        3 | 4 | 6 | 11 | 12 => psm,
        _ => 6,
    };

    let t0 = Instant::now();
    let output = Command::new(&exe)
        .arg(image_path)
        .arg("stdout")
        .arg("-l")
        .arg(&valid_lang)
        .arg("--psm")
        .arg(safe_psm.to_string())
        .arg("tsv")
        .output()
        .map_err(|e| format!("Failed launching Tesseract OCR: {e}"))?;

    let elapsed = t0.elapsed().as_millis();
    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        return Err(format!("Tesseract OCR exited with error: {}", stderr.trim()));
    }

    let tsv = String::from_utf8_lossy(&output.stdout);
    let mut lines_out: Vec<String> = Vec::new();
    let mut cur_line_words: Vec<String> = Vec::new();
    let mut prev_key: Option<(String, String, String, String)> = None;
    let mut conf_sum = 0.0f64;
    let mut conf_count = 0usize;

    for raw_line in tsv.lines().skip(1) {
        let cols: Vec<&str> = raw_line.split('\t').collect();
        if cols.len() < 12 {
            continue;
        }
        let level = cols[0];
        if level != "5" {
            continue;
        }
        let word = cols[11].trim();
        if word.is_empty() {
            continue;
        }
        let line_key = (
            cols[1].to_string(),
            cols[2].to_string(),
            cols[3].to_string(),
            cols[4].to_string(),
        );
        if let Some(ref pk) = prev_key {
            if pk != &line_key && !cur_line_words.is_empty() {
                lines_out.push(cur_line_words.join(" "));
                cur_line_words.clear();
            }
        }
        prev_key = Some(line_key);
        cur_line_words.push(word.to_string());

        if let Ok(c) = cols[10].trim().parse::<f64>() {
            if c >= 0.0 {
                conf_sum += c;
                conf_count += 1;
            }
        }
    }
    if !cur_line_words.is_empty() {
        lines_out.push(cur_line_words.join(" "));
    }

    let extracted_text = lines_out.join("\n").trim().to_string();
    let confidence = if conf_count > 0 {
        Some((conf_sum / conf_count as f64 * 10.0).round() / 10.0)
    } else {
        None
    };

    let (proc_status, warning) = if extracted_text.is_empty() {
        (
            "empty".to_string(),
            Some("OCR finished but no printed text was detected on this page.".to_string()),
        )
    } else {
        ("completed".to_string(), None)
    };

    Ok(OcrExtractionResult {
        extracted_text,
        confidence,
        word_count: conf_count,
        language: valid_lang,
        processing_time_ms: elapsed,
        status: proc_status,
        warning,
    })
}
