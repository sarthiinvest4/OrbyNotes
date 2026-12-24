use image::{
    imageops::{self, FilterType},
    DynamicImage, GenericImageView, GrayImage, ImageFormat, Luma, Rgb, RgbImage,
};
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::Path;

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct NormalizedPoint {
    pub x: f32,
    pub y: f32,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct NormalizedQuad {
    pub tl: NormalizedPoint,
    pub tr: NormalizedPoint,
    pub br: NormalizedPoint,
    pub bl: NormalizedPoint,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct CropRect {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct DocumentDetectResult {
    pub detected: bool,
    pub quad: Option<NormalizedQuad>,
    pub message: String,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct PageProcessOptions {
    pub rotation: i32,
    pub enhancement: String,
    pub brightness: i32,
    pub contrast: f32,
    pub crop: Option<CropRect>,
    pub quad: Option<NormalizedQuad>,
}

pub fn validate_image_extension(path: &Path) -> Result<ImageFormat, String> {
    let ext = path
        .extension()
        .and_then(|e| e.to_str())
        .map(|s| s.to_ascii_lowercase())
        .unwrap_or_default();
    match ext.as_str() {
        "jpg" | "jpeg" => Ok(ImageFormat::Jpeg),
        "png" => Ok(ImageFormat::Png),
        "webp" => Ok(ImageFormat::WebP),
        "tif" | "tiff" => Ok(ImageFormat::Tiff),
        _ => Err(format!(
            "Unsupported image format '.{ext}'. Supported: JPG, JPEG, PNG, WEBP, TIFF."
        )),
    }
}

pub fn decode_image_and_dims(path: &Path) -> Result<(u32, u32), String> {
    let img = image::open(path).map_err(|e| format!("Corrupted or unreadable image file: {e}"))?;
    Ok(img.dimensions())
}

pub fn save_thumbnail(src_path: &Path, thumb_path: &Path) -> Result<(u32, u32), String> {
    let img = image::open(src_path).map_err(|e| format!("Failed opening image for thumbnail: {e}"))?;
    let (w, h) = img.dimensions();
    let thumb = img.resize(260, 340, FilterType::Triangle);
    if let Some(parent) = thumb_path.parent() {
        fs::create_dir_all(parent).map_err(|e| format!("Thumbnail dir error: {e}"))?;
    }
    thumb
        .save_with_format(thumb_path, ImageFormat::Png)
        .map_err(|e| format!("Failed saving thumbnail: {e}"))?;
    Ok((w, h))
}

/// Lightweight 8GB-RAM-friendly Sobel edge boundary detector returning normalized document quad.
pub fn detect_document_bounds(src_path: &Path) -> Result<DocumentDetectResult, String> {
    let img = image::open(src_path).map_err(|e| format!("Failed reading image: {e}"))?;
    let small = img.resize(360, 360, FilterType::Triangle).to_luma8();
    let (w, h) = small.dimensions();
    if w < 32 || h < 32 {
        return Ok(DocumentDetectResult {
            detected: false,
            quad: None,
            message: "Image too small for automatic boundary detection; use manual crop.".to_string(),
        });
    }

    let mut min_x = w;
    let mut min_y = h;
    let mut max_x = 0u32;
    let mut max_y = 0u32;
    let mut edge_hits = 0u32;

    for y in 2..(h - 2) {
        for x in 2..(w - 2) {
            let gx = (small.get_pixel(x + 1, y)[0] as i32) - (small.get_pixel(x - 1, y)[0] as i32);
            let gy = (small.get_pixel(x, y + 1)[0] as i32) - (small.get_pixel(x, y - 1)[0] as i32);
            let mag = gx.abs() + gy.abs();
            if mag > 95 {
                edge_hits += 1;
                if x < min_x {
                    min_x = x;
                }
                if x > max_x {
                    max_x = x;
                }
                if y < min_y {
                    min_y = y;
                }
                if y > max_y {
                    max_y = y;
                }
            }
        }
    }

    let area_ratio = if max_x > min_x && max_y > min_y {
        ((max_x - min_x) * (max_y - min_y)) as f32 / (w * h) as f32
    } else {
        0.0
    };

    if edge_hits < 60 || area_ratio < 0.15 {
        return Ok(DocumentDetectResult {
            detected: false,
            quad: None,
            message: "Could not reliably isolate document edges; manual crop is ready.".to_string(),
        });
    }

    let x1 = (min_x as f32 / w as f32).clamp(0.0, 0.9);
    let y1 = (min_y as f32 / h as f32).clamp(0.0, 0.9);
    let x2 = (max_x as f32 / w as f32).clamp(x1 + 0.1, 1.0);
    let y2 = (max_y as f32 / h as f32).clamp(y1 + 0.1, 1.0);

    Ok(DocumentDetectResult {
        detected: true,
        quad: Some(NormalizedQuad {
            tl: NormalizedPoint { x: x1, y: y1 },
            tr: NormalizedPoint { x: x2, y: y1 },
            br: NormalizedPoint { x: x2, y: y2 },
            bl: NormalizedPoint { x: x1, y: y2 },
        }),
        message: "Detected document boundaries; adjust corners or apply crop.".to_string(),
    })
}

fn solve_homography_unit_square_to_quad(quad: &NormalizedQuad, src_w: f32, src_h: f32) -> Option<[f64; 9]> {
    // Maps unit square (u, v) in [0,1]^2 to source pixel coordinates (x, y)
    let x0 = (quad.tl.x * src_w) as f64;
    let y0 = (quad.tl.y * src_h) as f64;
    let x1 = (quad.tr.x * src_w) as f64;
    let y1 = (quad.tr.y * src_h) as f64;
    let x2 = (quad.br.x * src_w) as f64;
    let y2 = (quad.br.y * src_h) as f64;
    let x3 = (quad.bl.x * src_w) as f64;
    let y3 = (quad.bl.y * src_h) as f64;

    let dx1 = x1 - x2;
    let dy1 = y1 - y2;
    let dx2 = x3 - x2;
    let dy2 = y3 - y2;
    let sx = x0 - x1 + x2 - x3;
    let sy = y0 - y1 + y2 - y3;

    let det = dx1 * dy2 - dx2 * dy1;
    if det.abs() < 1e-6 {
        return None;
    }
    let g = (sx * dy2 - dx2 * sy) / det;
    let h = (dx1 * sy - sx * dy1) / det;
    let a = x1 - x0 + g * x1;
    let b = x3 - x0 + h * x3;
    let c = x0;
    let d = y1 - y0 + g * y1;
    let e = y3 - y0 + h * y3;
    let f = y0;

    Some([a, b, c, d, e, f, g, h, 1.0])
}

fn perspective_warp_quad(img: &DynamicImage, quad: &NormalizedQuad) -> DynamicImage {
    let rgb = img.to_rgb8();
    let (sw, sh) = rgb.dimensions();
    let Some(m) = solve_homography_unit_square_to_quad(quad, sw as f32, sh as f32) else {
        return img.clone();
    };

    let top_w = (((quad.tr.x - quad.tl.x) * sw as f32).hypot((quad.tr.y - quad.tl.y) * sh as f32)) as u32;
    let bot_w = (((quad.br.x - quad.bl.x) * sw as f32).hypot((quad.br.y - quad.bl.y) * sh as f32)) as u32;
    let left_h = (((quad.bl.x - quad.tl.x) * sw as f32).hypot((quad.bl.y - quad.tl.y) * sh as f32)) as u32;
    let right_h = (((quad.br.x - quad.tr.x) * sw as f32).hypot((quad.br.y - quad.tr.y) * sh as f32)) as u32;

    let out_w = top_w.max(bot_w).clamp(32, 3200);
    let out_h = left_h.max(right_h).clamp(32, 3200);

    let mut out = RgbImage::new(out_w, out_h);
    for oy in 0..out_h {
        let v = oy as f64 / (out_h - 1).max(1) as f64;
        for ox in 0..out_w {
            let u = ox as f64 / (out_w - 1).max(1) as f64;
            let denom = m[6] * u + m[7] * v + m[8];
            if denom.abs() < 1e-6 {
                continue;
            }
            let sx = ((m[0] * u + m[1] * v + m[2]) / denom).clamp(0.0, (sw - 1) as f64);
            let sy = ((m[3] * u + m[4] * v + m[5]) / denom).clamp(0.0, (sh - 1) as f64);
            let px = rgb.get_pixel(sx.round() as u32, sy.round() as u32);
            out.put_pixel(ox, oy, *px);
        }
    }
    DynamicImage::ImageRgb8(out)
}

fn apply_adaptive_threshold(gray: &GrayImage) -> GrayImage {
    let (w, h) = gray.dimensions();
    // Integral image for fast O(1) local mean (8GB RAM friendly)
    let stride = (w + 1) as usize;
    let mut integral = vec![0u64; stride * (h + 1) as usize];
    for y in 0..h {
        let mut row_sum = 0u64;
        for x in 0..w {
            row_sum += gray.get_pixel(x, y)[0] as u64;
            let idx = (y as usize + 1) * stride + (x as usize + 1);
            integral[idx] = integral[idx - stride] + row_sum;
        }
    }

    let radius = 12i32;
    let mut out = GrayImage::new(w, h);
    for y in 0..h {
        let y0 = (y as i32 - radius).max(0) as usize;
        let y1 = (y as i32 + radius).min(h as i32 - 1) as usize + 1;
        for x in 0..w {
            let x0 = (x as i32 - radius).max(0) as usize;
            let x1 = (x as i32 + radius).min(w as i32 - 1) as usize + 1;
            let sum = integral[y1 * stride + x1] + integral[y0 * stride + x0]
                - integral[y0 * stride + x1]
                - integral[y1 * stride + x0];
            let area = ((y1 - y0) * (x1 - x0)) as u64;
            let mean = (sum / area.max(1)) as i32;
            let val = gray.get_pixel(x, y)[0] as i32;
            let bin = if val < mean - 10 { 0u8 } else { 255u8 };
            out.put_pixel(x, y, Luma([bin]));
        }
    }
    out
}

fn apply_sharpen(rgb: &RgbImage) -> RgbImage {
    let (w, h) = rgb.dimensions();
    if w < 3 || h < 3 {
        return rgb.clone();
    }
    let mut out = rgb.clone();
    for y in 1..(h - 1) {
        for x in 1..(w - 1) {
            let c = rgb.get_pixel(x, y);
            let l = rgb.get_pixel(x - 1, y);
            let r = rgb.get_pixel(x + 1, y);
            let u = rgb.get_pixel(x, y - 1);
            let d = rgb.get_pixel(x, y + 1);
            let mut ch = [0u8; 3];
            for k in 0..3 {
                let v = 5 * c[k] as i32 - l[k] as i32 - r[k] as i32 - u[k] as i32 - d[k] as i32;
                ch[k] = v.clamp(0, 255) as u8;
            }
            out.put_pixel(x, y, Rgb(ch));
        }
    }
    out
}

pub fn process_page_image(
    original_path: &Path,
    processed_path: &Path,
    thumbnail_path: &Path,
    opts: &PageProcessOptions,
) -> Result<(u32, u32), String> {
    let mut img =
        image::open(original_path).map_err(|e| format!("Failed opening original image: {e}"))?;

    if let Some(ref quad) = opts.quad {
        img = perspective_warp_quad(&img, quad);
    } else if let Some(ref crop) = opts.crop {
        let (w, h) = img.dimensions();
        let cx = (crop.x.clamp(0.0, 0.95) * w as f32).round() as u32;
        let cy = (crop.y.clamp(0.0, 0.95) * h as f32).round() as u32;
        let cw = (crop.width.clamp(0.05, 1.0) * w as f32).round() as u32;
        let ch = (crop.height.clamp(0.05, 1.0) * h as f32).round() as u32;
        let safe_w = cw.min(w.saturating_sub(cx)).max(1);
        let safe_h = ch.min(h.saturating_sub(cy)).max(1);
        img = img.crop_imm(cx, cy, safe_w, safe_h);
    }

    img = match ((opts.rotation % 360) + 360) % 360 {
        90 => img.rotate90(),
        180 => img.rotate180(),
        270 => img.rotate270(),
        _ => img,
    };

    if opts.brightness != 0 {
        img = img.brighten(opts.brightness.clamp(-80, 80));
    }
    if (opts.contrast - 1.0).abs() > 0.05 {
        let delta = (opts.contrast - 1.0) * 45.0;
        img = img.adjust_contrast(delta.clamp(-60.0, 80.0));
    }

    let final_img = match opts.enhancement.as_str() {
        "grayscale" => DynamicImage::ImageLuma8(img.to_luma8()),
        "bw" => {
            let mut gray = img.to_luma8();
            for p in gray.pixels_mut() {
                p[0] = if p[0] > 140 { 255 } else { 0 };
            }
            DynamicImage::ImageLuma8(gray)
        }
        "adaptive_threshold" => DynamicImage::ImageLuma8(apply_adaptive_threshold(&img.to_luma8())),
        "contrast" => img.adjust_contrast(30.0),
        "sharpen" => DynamicImage::ImageRgb8(apply_sharpen(&img.to_rgb8())),
        _ => img,
    };

    if let Some(parent) = processed_path.parent() {
        fs::create_dir_all(parent).map_err(|e| format!("Failed creating processed dir: {e}"))?;
    }
    final_img
        .save_with_format(processed_path, ImageFormat::Png)
        .map_err(|e| format!("Failed saving processed image: {e}"))?;

    let (pw, ph) = final_img.dimensions();
    let thumb = imageops::resize(&final_img, 260, ((260 * ph) / pw.max(1)).max(1), FilterType::Triangle);
    if let Some(parent) = thumbnail_path.parent() {
        fs::create_dir_all(parent).map_err(|e| format!("Failed creating thumbnail dir: {e}"))?;
    }
    DynamicImage::ImageRgba8(thumb)
        .save_with_format(thumbnail_path, ImageFormat::Png)
        .map_err(|e| format!("Failed updating thumbnail: {e}"))?;

    Ok((pw, ph))
}
