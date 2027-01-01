//! Chế độ chân dung: làm mờ phông, chỉ giữ lại người.
//!
//! Người được xác định từ khuôn mặt do camera phát hiện (không có mô hình tách người): quanh mỗi khuôn mặt dựng một hình elip
//! phủ đầu + vai + thân trên, mép mềm; ngoài elip là phông bị làm mờ. Độ mờ mô phỏng khẩu độ: f/1.4 mờ nhiều nhất, f/16 gần như không mờ.
//! Elip chỉ là xấp xỉ: tóc rối, tay giơ ra ngoài hay vật cầm trên tay sẽ bị mờ lẫn phông.
use image::RgbImage;

pub const F_MIN: f32 = 1.4;
pub const F_MAX: f32 = 16.0;

/// Một khuôn mặt, toạ độ chuẩn hoá 0..1 trong khung JPEG (hướng cảm biến, chưa xoay).
#[derive(Clone)]
pub struct NFace {
    /// x0, y0, x1, y1
    pub rect: [f32; 4],
}

#[derive(Clone)]
pub struct Job {
    pub faces: Vec<NFace>,
    /// hướng "xuống" (từ đầu tới chân) theo điểm ảnh của khung JPEG chưa xoay, độ dài 1
    pub down: (f32, f32),
    pub fnum: f32,
}

pub fn f_from_pos(p: f32) -> f32 {
    F_MIN * (F_MAX / F_MIN).powf(p.clamp(0.0, 1.0))
}

pub fn pos_from_f(f: f32) -> f32 {
    ((f.clamp(F_MIN, F_MAX) / F_MIN).ln() / (F_MAX / F_MIN).ln()).clamp(0.0, 1.0)
}

/// 1 = f/1.4 (mờ mạnh nhất), 0 = f/16 (không mờ).
pub fn strength(f: f32) -> f32 {
    1.0 - pos_from_f(f)
}

fn smoothstep(e0: f32, e1: f32, x: f32) -> f32 {
    let t = ((x - e0) / (e1 - e0)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// Elip người quanh một khuôn mặt, trong toạ độ điểm ảnh: trục dài theo hướng "xuống".
#[derive(Clone, Copy)]
struct Ell {
    cx: f32,
    cy: f32,
    ax: f32,
    ay: f32,
    bx: f32,
    by: f32,
    ra: f32,
    rb: f32,
}

fn ellipse_for(rect_px: [f32; 4], down: (f32, f32)) -> Ell {
    let (fw, fh) = ((rect_px[2] - rect_px[0]).abs(), (rect_px[3] - rect_px[1]).abs());
    let s = fw.max(fh).max(1.0);
    let (fx, fy) = ((rect_px[0] + rect_px[2]) * 0.5, (rect_px[1] + rect_px[3]) * 0.5);
    let len = (down.0 * down.0 + down.1 * down.1).sqrt().max(1e-6);
    let (ax, ay) = (down.0 / len, down.1 / len);
    Ell { cx: fx + ax * 1.15 * s, cy: fy + ay * 1.15 * s, ax, ay, bx: -ay, by: ax, ra: 2.4 * s, rb: 1.45 * s }
}

fn mask_at(ells: &[Ell], px: f32, py: f32) -> f32 {
    let mut m = 0.0f32;
    for e in ells {
        let (dx, dy) = (px - e.cx, py - e.cy);
        let a = (dx * e.ax + dy * e.ay) / e.ra;
        let b = (dx * e.bx + dy * e.by) / e.rb;
        let t = (a * a + b * b).sqrt();
        m = m.max(1.0 - smoothstep(0.85, 1.3, t));
    }
    m
}

/// Làm mờ hộp một chiều trên một dòng (kẹp biên); `stride` là bước giữa hai mẫu liên tiếp.
fn blur_line(src: &[u8], dst: &mut [u8], start: usize, stride: usize, n: usize, r: usize) {
    let win = (2 * r + 1) as u32;
    let mut sum: u32 = 0;
    for k in 0..=2 * r {
        let i = (k as isize - r as isize).clamp(0, n as isize - 1) as usize;
        sum += src[start + i * stride] as u32;
    }
    for i in 0..n {
        dst[start + i * stride] = ((sum + win / 2) / win) as u8;
        let add = (i + r + 1).min(n - 1);
        let sub = (i as isize - r as isize).max(0) as usize;
        sum = sum + src[start + add * stride] as u32 - src[start + sub * stride] as u32;
    }
}

/// 3 lượt làm mờ hộp ngang + dọc ≈ làm mờ Gauss (ảnh RGB xen kẽ).
fn blur_rgb(img: &mut Vec<u8>, w: usize, h: usize, r: usize) {
    let mut tmp = vec![0u8; img.len()];
    for _ in 0..3 {
        for y in 0..h {
            for c in 0..3 {
                blur_line(img, &mut tmp, y * w * 3 + c, 3, w, r);
            }
        }
        for x in 0..w {
            for c in 0..3 {
                blur_line(&tmp, img, x * 3 + c, w * 3, h, r);
            }
        }
    }
}

/// Làm mờ phông, giữ người. `job.faces` rỗng thì trả về ảnh gốc.
pub fn process(img: &RgbImage, job: &Job) -> RgbImage {
    let s = strength(job.fnum);
    let (w, h) = (img.width() as usize, img.height() as usize);
    if s < 0.03 || job.faces.is_empty() || w < 64 || h < 64 {
        return img.clone();
    }
    let ells: Vec<Ell> = job
        .faces
        .iter()
        .map(|f| ellipse_for([f.rect[0] * w as f32, f.rect[1] * h as f32, f.rect[2] * w as f32, f.rect[3] * h as f32], job.down))
        .collect();

    // ảnh thu nhỏ 1/4 (trung bình khối 4x4) rồi làm mờ: nhanh, và mờ tại độ phân giải thấp trông tự nhiên hơn
    const Q: usize = 4;
    let (qw, qh) = ((w / Q).max(1), (h / Q).max(1));
    let raw = img.as_raw();
    let mut q = vec![0u8; qw * qh * 3];
    for qy in 0..qh {
        for qx in 0..qw {
            let mut acc = [0u32; 3];
            let mut n = 0u32;
            for dy in 0..Q {
                let y = (qy * Q + dy).min(h - 1);
                for dx in 0..Q {
                    let x = (qx * Q + dx).min(w - 1);
                    let p = (y * w + x) * 3;
                    acc[0] += raw[p] as u32;
                    acc[1] += raw[p + 1] as u32;
                    acc[2] += raw[p + 2] as u32;
                    n += 1;
                }
            }
            let o = (qy * qw + qx) * 3;
            q[o] = (acc[0] / n) as u8;
            q[o + 1] = (acc[1] / n) as u8;
            q[o + 2] = (acc[2] / n) as u8;
        }
    }
    let r = ((s * 0.016 * w.max(h) as f32) / Q as f32).round().clamp(1.0, 40.0) as usize;
    blur_rgb(&mut q, qw, qh, r);

    // mặt nạ ở lưới 1/8, nội suy song tuyến khi ghép
    const G: usize = 8;
    let (mw, mh) = ((w + G - 1) / G + 1, (h + G - 1) / G + 1);
    let mut mask = vec![0f32; mw * mh];
    for gy in 0..mh {
        for gx in 0..mw {
            mask[gy * mw + gx] = mask_at(&ells, (gx * G) as f32, (gy * G) as f32);
        }
    }

    let mut out = img.clone();
    let o: &mut [u8] = &mut *out;
    for y in 0..h {
        let (gy, fy) = (y / G, (y % G) as f32 / G as f32);
        let gy1 = (gy + 1).min(mh - 1);
        // toạ độ trong ảnh 1/4 (căn tâm điểm ảnh)
        let qyf = ((y as f32 + 0.5) / Q as f32 - 0.5).clamp(0.0, (qh - 1) as f32);
        let (qy0, qfy) = (qyf as usize, qyf - (qyf as usize) as f32);
        let qy1 = (qy0 + 1).min(qh - 1);
        for x in 0..w {
            let (gx, fx) = (x / G, (x % G) as f32 / G as f32);
            let gx1 = (gx + 1).min(mw - 1);
            let m = (mask[gy * mw + gx] * (1.0 - fx) + mask[gy * mw + gx1] * fx) * (1.0 - fy)
                + (mask[gy1 * mw + gx] * (1.0 - fx) + mask[gy1 * mw + gx1] * fx) * fy;
            if m >= 0.999 {
                continue;
            }
            let qxf = ((x as f32 + 0.5) / Q as f32 - 0.5).clamp(0.0, (qw - 1) as f32);
            let (qx0, qfx) = (qxf as usize, qxf - (qxf as usize) as f32);
            let qx1 = (qx0 + 1).min(qw - 1);
            let p = (y * w + x) * 3;
            for c in 0..3 {
                let a = q[(qy0 * qw + qx0) * 3 + c] as f32;
                let b = q[(qy0 * qw + qx1) * 3 + c] as f32;
                let cc = q[(qy1 * qw + qx0) * 3 + c] as f32;
                let d = q[(qy1 * qw + qx1) * 3 + c] as f32;
                let blur = (a * (1.0 - qfx) + b * qfx) * (1.0 - qfy) + (cc * (1.0 - qfx) + d * qfx) * qfy;
                let v = m * o[p + c] as f32 + (1.0 - m) * blur;
                o[p + c] = (v + 0.5).clamp(0.0, 255.0) as u8;
            }
        }
    }
    out
}

/// Đoạn APP1 Exif (gồm cả marker và độ dài) của một JPEG.
fn find_exif(j: &[u8]) -> Option<&[u8]> {
    let mut i = 2usize;
    while i + 4 <= j.len() && j[i] == 0xFF {
        let m = j[i + 1];
        if m == 0xDA || m == 0xD9 {
            break;
        }
        let len = ((j[i + 2] as usize) << 8) | j[i + 3] as usize;
        if len < 2 || i + 2 + len > j.len() {
            break;
        }
        if m == 0xE1 && len >= 8 && &j[i + 4..i + 10] == b"Exif\0\0" {
            return Some(&j[i..i + 2 + len]);
        }
        i += 2 + len;
    }
    None
}

/// Chèn APP1 Exif của JPEG gốc vào JPEG mới (sau SOI và APP0 nếu có) để giữ hướng ảnh và thông tin chụp.
fn copy_exif(orig: &[u8], new: &[u8]) -> Vec<u8> {
    let exif = match find_exif(orig) {
        Some(e) => e,
        None => return new.to_vec(),
    };
    if new.len() < 4 || new[0] != 0xFF || new[1] != 0xD8 {
        return new.to_vec();
    }
    let mut at = 2usize;
    if new[2] == 0xFF && new[3] == 0xE0 && new.len() >= 6 {
        let len = ((new[4] as usize) << 8) | new[5] as usize;
        if 2 + 2 + len <= new.len() {
            at = 2 + 2 + len;
        }
    }
    let mut out = Vec::with_capacity(new.len() + exif.len());
    out.extend_from_slice(&new[..at]);
    out.extend_from_slice(exif);
    out.extend_from_slice(&new[at..]);
    out
}

/// JPEG camera → JPEG đã làm mờ phông (cùng độ phân giải, chất lượng 95, giữ EXIF).
pub fn process_jpeg(jpeg: &[u8], job: &Job) -> Result<Vec<u8>, String> {
    use image::ImageEncoder;
    let img = image::load_from_memory(jpeg).map_err(|e| format!("Giải mã JPEG lỗi: {}", e))?.to_rgb8();
    let out = process(&img, job);
    let mut buf: Vec<u8> = Vec::new();
    image::codecs::jpeg::JpegEncoder::new_with_quality(&mut buf, 95)
        .write_image(out.as_raw(), out.width(), out.height(), image::ExtendedColorType::Rgb8)
        .map_err(|e| e.to_string())?;
    Ok(copy_exif(jpeg, &buf))
}
