//! AI khử nhiễu / khử nhòe NAFNet chạy ngay trên máy bằng `tract` (suy luận ONNX thuần Rust).
//!
//! Mô hình là tệp ngoài (không đóng gói trong APK), đặt trong thư mục `models` cạnh `config.txt`:
//!   nafnet_denoise.onnx  (NAFNet-SIDD-width32)    nafnet_deblur.onnx  (NAFNet-GoPro-width32)
//! xuất bằng `tools/export_nafnet_onnx.py`: đầu vào cố định 1x3x256x256, RGB, giá trị 0..1.
//!
//! Chạy 256x256 trên ảnh 12 MP là quá nặng cho điện thoại, nên ảnh được thu nhỏ (cạnh dài ≤ max_side), chạy mô hình
//! theo ô chồng nhau rồi chuyển *phần dư* (kết quả − đầu vào) trở lại ảnh gốc: giữ nguyên chi tiết độ phân giải đầy đủ,
//! chỉ sửa nhiễu/nhòe ở thang thô. Khử nhòe chuyển động lớn (nhiều điểm ảnh) làm tốt hơn nhiễu hạt mịn.
use image::RgbImage;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Duration, Instant};
use tract_onnx::prelude::*;

const TILE: usize = 256; // cạnh ô, phải khớp với tệp ONNX (bội số của 16)
const OVERLAP: usize = 16; // viền chồng mỗi cạnh
const FEATHER: usize = 32; // đoạn làm mờ mép khi trộn các ô

type Runner = Arc<dyn Fn(&[f32]) -> Result<Vec<f32>, String> + Send + Sync>;

static CACHE: OnceLock<Mutex<Vec<(PathBuf, Runner)>>> = OnceLock::new();

fn load(path: &Path) -> Result<Runner, String> {
    let model = tract_onnx::onnx()
        .model_for_path(path)
        .map_err(|e| format!("Đọc mô hình lỗi: {}", e))?
        .with_input_fact(0, InferenceFact::dt_shape(f32::datum_type(), tvec!(1usize, 3, TILE, TILE)))
        .map_err(|e| format!("Đặt kích thước đầu vào lỗi: {}", e))?
        .into_optimized()
        .map_err(|e| format!("Tối ưu mô hình lỗi: {}", e))?
        .into_runnable()
        .map_err(|e| format!("Dựng mô hình lỗi: {}", e))?;
    let f = move |data: &[f32]| -> Result<Vec<f32>, String> {
        let t = Tensor::from_shape(&[1, 3, TILE, TILE], data).map_err(|e| e.to_string())?;
        let out = model.run(tvec!(TValue::from(t))).map_err(|e| format!("Chạy mô hình lỗi: {}", e))?;
        let v = out[0].to_array_view::<f32>().map_err(|e| e.to_string())?;
        Ok(v.iter().copied().collect())
    };
    Ok(Arc::new(f))
}

/// Mô hình đã nạp được giữ lại (tối đa 2) để ảnh sau không phải nạp lại.
fn runner(path: &Path) -> Result<Runner, String> {
    let cache = CACHE.get_or_init(|| Mutex::new(Vec::new()));
    let mut g = cache.lock().map_err(|_| "Khoá bộ nhớ đệm mô hình lỗi".to_string())?;
    if let Some((_, r)) = g.iter().find(|(p, _)| p == path) {
        return Ok(r.clone());
    }
    let r = load(path)?;
    if g.len() >= 2 {
        g.remove(0);
    }
    g.push((path.to_path_buf(), r.clone()));
    Ok(r)
}

/// Chỉ số phản xạ biên.
fn refl(i: isize, n: usize) -> usize {
    if n <= 1 {
        return 0;
    }
    let n = n as isize;
    let mut i = i;
    loop {
        if i < 0 {
            i = -i;
        } else if i >= n {
            i = 2 * (n - 1) - i;
        } else {
            break;
        }
    }
    i as usize
}

fn wt(u: usize) -> f32 {
    ((u + 1).min(TILE - u) as f32 / FEATHER as f32).min(1.0)
}

fn build_tile(img: &RgbImage, x0: isize, y0: isize) -> Vec<f32> {
    let (w, h) = (img.width() as usize, img.height() as usize);
    let raw = img.as_raw();
    let mut t = vec![0f32; 3 * TILE * TILE];
    for ty in 0..TILE {
        let sy = refl(y0 + ty as isize, h);
        for tx in 0..TILE {
            let sx = refl(x0 + tx as isize, w);
            let p = (sy * w + sx) * 3;
            let o = ty * TILE + tx;
            t[o] = raw[p] as f32 / 255.0;
            t[TILE * TILE + o] = raw[p + 1] as f32 / 255.0;
            t[2 * TILE * TILE + o] = raw[p + 2] as f32 / 255.0;
        }
    }
    t
}

/// Chạy mô hình trên toàn ảnh theo ô chồng nhau, trộn mép tuyến tính.
fn run_model(run: &Runner, img: &RgbImage, threads: usize, label: &str, prog: &mut dyn FnMut(&str, i32)) -> Result<RgbImage, String> {
    let (w, h) = (img.width() as usize, img.height() as usize);
    if w < 64 || h < 64 {
        return Err("Ảnh quá nhỏ cho AI".to_string());
    }
    let step = TILE - 2 * OVERLAP;
    let nx = (w + step - 1) / step;
    let ny = (h + step - 1) / step;
    let mut tiles: Vec<(isize, isize)> = Vec::with_capacity(nx * ny);
    for j in 0..ny {
        for i in 0..nx {
            tiles.push(((i * step) as isize - OVERLAP as isize, (j * step) as isize - OVERLAP as isize));
        }
    }
    let total = tiles.len();
    let next = AtomicUsize::new(0);
    let done = AtomicUsize::new(0);
    let err: Mutex<Option<String>> = Mutex::new(None);
    let acc: Mutex<(Vec<f32>, Vec<f32>)> = Mutex::new((vec![0f32; w * h * 3], vec![0f32; w * h]));
    let threads = threads.clamp(1, 4).min(total);
    prog(&format!("{}: 0/{}", label, total), 0);
    std::thread::scope(|sc| {
        let mut hs = Vec::with_capacity(threads);
        for _ in 0..threads {
            hs.push(sc.spawn(|| loop {
                let i = next.fetch_add(1, Ordering::SeqCst);
                if i >= total {
                    break;
                }
                if err.lock().map(|e| e.is_some()).unwrap_or(true) {
                    break;
                }
                let (x0, y0) = tiles[i];
                let input = build_tile(img, x0, y0);
                match run(&input) {
                    Ok(out) => {
                        if out.len() < 3 * TILE * TILE {
                            if let Ok(mut e) = err.lock() {
                                *e = Some("Đầu ra mô hình sai kích thước".to_string());
                            }
                            break;
                        }
                        if let Ok(mut g) = acc.lock() {
                            let (a, ws) = &mut *g;
                            for ty in 0..TILE {
                                let y = y0 + ty as isize;
                                if y < 0 || y >= h as isize {
                                    continue;
                                }
                                let wy = wt(ty);
                                for tx in 0..TILE {
                                    let x = x0 + tx as isize;
                                    if x < 0 || x >= w as isize {
                                        continue;
                                    }
                                    let wgt = wy * wt(tx);
                                    let o = ty * TILE + tx;
                                    let p = y as usize * w + x as usize;
                                    a[p * 3] += wgt * out[o];
                                    a[p * 3 + 1] += wgt * out[TILE * TILE + o];
                                    a[p * 3 + 2] += wgt * out[2 * TILE * TILE + o];
                                    ws[p] += wgt;
                                }
                            }
                        }
                    }
                    Err(e) => {
                        if let Ok(mut g) = err.lock() {
                            *g = Some(e);
                        }
                        break;
                    }
                }
                done.fetch_add(1, Ordering::SeqCst);
            }));
        }
        // luồng gọi báo tiến độ cho tới khi mọi luồng việc kết thúc
        while !hs.iter().all(|h| h.is_finished()) {
            let d = done.load(Ordering::SeqCst);
            prog(&format!("{}: {}/{}", label, d, total), (d * 100 / total.max(1)) as i32);
            std::thread::sleep(Duration::from_millis(400));
        }
    });
    if let Ok(e) = err.lock() {
        if let Some(m) = e.as_ref() {
            return Err(m.clone());
        }
    }
    if done.load(Ordering::SeqCst) < total {
        return Err("AI dừng giữa chừng".to_string());
    }
    let (a, ws) = acc.into_inner().map_err(|_| "Khoá kết quả lỗi".to_string())?;
    let mut out = vec![0u8; w * h * 3];
    for p in 0..w * h {
        let k = ws[p].max(1e-6);
        for c in 0..3 {
            out[p * 3 + c] = ((a[p * 3 + c] / k) * 255.0 + 0.5).clamp(0.0, 255.0) as u8;
        }
    }
    RgbImage::from_raw(w as u32, h as u32, out).ok_or_else(|| "Tạo ảnh AI lỗi".to_string())
}

/// img += nội suy song tuyến của (after − before) từ độ phân giải nhỏ lên độ phân giải đầy đủ.
fn apply_residual(img: &RgbImage, before: &RgbImage, after: &RgbImage) -> RgbImage {
    let (w, h) = (img.width() as usize, img.height() as usize);
    let (sw, sh) = (before.width() as usize, before.height() as usize);
    let (b, a) = (before.as_raw(), after.as_raw());
    let src = img.as_raw();
    let mut out = vec![0u8; w * h * 3];
    let fx = sw as f32 / w as f32;
    let fy = sh as f32 / h as f32;
    for y in 0..h {
        let gy = ((y as f32 + 0.5) * fy - 0.5).clamp(0.0, (sh - 1) as f32);
        let y0 = gy as usize;
        let y1 = (y0 + 1).min(sh - 1);
        let ay = gy - y0 as f32;
        for x in 0..w {
            let gx = ((x as f32 + 0.5) * fx - 0.5).clamp(0.0, (sw - 1) as f32);
            let x0 = gx as usize;
            let x1 = (x0 + 1).min(sw - 1);
            let ax = gx - x0 as f32;
            let (w00, w10, w01, w11) = ((1.0 - ax) * (1.0 - ay), ax * (1.0 - ay), (1.0 - ax) * ay, ax * ay);
            let (i00, i10, i01, i11) = ((y0 * sw + x0) * 3, (y0 * sw + x1) * 3, (y1 * sw + x0) * 3, (y1 * sw + x1) * 3);
            let o = (y * w + x) * 3;
            for c in 0..3 {
                let d = |i: usize| a[i + c] as f32 - b[i + c] as f32;
                let delta = d(i00) * w00 + d(i10) * w10 + d(i01) * w01 + d(i11) * w11;
                out[o + c] = (src[o + c] as f32 + delta + 0.5).clamp(0.0, 255.0) as u8;
            }
        }
    }
    RgbImage::from_raw(w as u32, h as u32, out).unwrap_or_else(|| img.clone())
}

fn model_path(dir: &Path, name: &str) -> Result<PathBuf, String> {
    let p = dir.join(name);
    if p.is_file() {
        Ok(p)
    } else {
        Err(format!("Chưa có mô hình {}", p.display()))
    }
}

/// mode: 1 = khử nhiễu, 2 = khử nhòe, 3 = cả hai (khử nhiễu trước). Lỗi → người gọi giữ ảnh gốc.
pub fn enhance(img: &RgbImage, models_dir: &Path, mode: i32, max_side: usize, prog: &mut dyn FnMut(&str, i32)) -> Result<RgbImage, String> {
    let t0 = Instant::now();
    let mut stages: Vec<(&str, PathBuf)> = Vec::new();
    if mode == 1 || mode == 3 {
        stages.push(("AI khử nhiễu", model_path(models_dir, "nafnet_denoise.onnx")?));
    }
    if mode == 2 || mode == 3 {
        stages.push(("AI khử nhòe", model_path(models_dir, "nafnet_deblur.onnx")?));
    }
    if stages.is_empty() {
        return Err("AI đang tắt".to_string());
    }
    let (w, h) = (img.width() as usize, img.height() as usize);
    let long = w.max(h);
    let small = if long > max_side {
        let s = max_side as f32 / long as f32;
        let nw = ((w as f32 * s).round() as u32).max(64);
        let nh = ((h as f32 * s).round() as u32).max(64);
        image::imageops::resize(img, nw, nh, image::imageops::FilterType::Triangle)
    } else {
        img.clone()
    };
    let threads = std::thread::available_parallelism().map(|v| v.get() / 2).unwrap_or(1).clamp(1, 2);
    let mut cur = small.clone();
    for (label, path) in stages.iter() {
        prog(&format!("{}: nạp mô hình…", label), -1);
        let run = runner(path)?;
        cur = run_model(&run, &cur, threads, label, prog)?;
    }
    let out = if long > max_side { apply_residual(img, &small, &cur) } else { cur };
    prog(&format!("AI xong sau {} giây", t0.elapsed().as_secs()), 100);
    Ok(out)
}
