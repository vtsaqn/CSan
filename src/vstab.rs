//! Ổn định video offline (MP4 → MP4), dùng lại thuật toán của plugin CSar Stab (stab-plugin/src/stab.rs):
//! ước lượng dịch chuyển toàn cục theo kim tự tháp (SAD) rồi dịch + phóng nhẹ khung bằng nội suy song tuyến.
//! Khác bản phát trực tiếp: ở đây biết trước cả đoạn video nên làm mượt đường đi của camera theo cả hai chiều thời gian
//! (lọc Gauss, không nhân quả) → ổn định tốt hơn, không bị "trễ hội tụ" ở các khung đầu.
//!
//! Các bước: lượt 1 giải mã + ước lượng chuyển động → làm mượt đường đi → lượt 2 giải mã + dịch/phóng khung +
//! mã hóa lại → ghép MP4 cùng track âm thanh gốc (sao chép nguyên mẫu, không mã hóa lại âm thanh).
//! Mốc thời gian từng khung được giữ nguyên nên vị trí ảnh chính trong Live Photo không đổi.
use crate::stream::BufEncoder;
use crate::tik::{mime_of, open_extractor};
use crate::video::*;
use std::os::fd::AsRawFd;
use std::path::{Path, PathBuf};
use std::ptr::null_mut;
use std::time::{Duration, Instant};

const COLOR_I420: i32 = 19; // COLOR_FormatYUV420Planar; 21 = NV12 và 0x7F420888 (linh hoạt) được coi là NV12
const TOTAL_LIMIT: Duration = Duration::from_secs(240);

pub struct Opts {
    /// 0..1: mức bù chuyển động (1 = bù hết phần rung)
    pub strength: f32,
    /// 0.7..1: phần khung được giữ lại (0.95 = phóng 5% để giấu viền khi dịch)
    pub crop: f32,
    /// góc xoay dự phòng (độ) nếu track video không ghi rotation
    pub orient: i32,
}

// ---------------------------------------------------------------- thuật toán (port từ stab-plugin/src/stab.rs)

fn down2(src: &[u8], w: usize, h: usize) -> Vec<u8> {
    let (nw, nh) = (w / 2, h / 2);
    let mut o = vec![0u8; nw * nh];
    for y in 0..nh {
        for x in 0..nw {
            let i = (2 * y) * w + 2 * x;
            let s = src[i] as u32 + src[i + 1] as u32 + src[i + w] as u32 + src[i + w + 1] as u32;
            o[y * nw + x] = ((s + 2) / 4) as u8;
        }
    }
    o
}

/// Tìm (dx,dy) sao cho cur(x+dx,y+dy) ≈ prev(x,y) quanh tâm (cx,cy), bán kính rad.
fn search(prev: &[u8], cur: &[u8], w: usize, h: usize, cx: i32, cy: i32, rad: i32, step: usize) -> (i32, i32) {
    let margin = ((w.min(h) / 8) as i32).max(cx.abs().max(cy.abs()) + rad + 2) as usize;
    if margin * 2 + 8 >= w.min(h) {
        return (0, 0);
    }
    let (x0, x1, y0, y1) = (margin, w - margin, margin, h - margin);
    let mut best = u64::MAX;
    let mut bd = (cx, cy);
    for dy in (cy - rad)..=(cy + rad) {
        for dx in (cx - rad)..=(cx + rad) {
            let mut sad = 0u64;
            let mut n = 0u64;
            let mut y = y0;
            while y < y1 {
                let ry = (y as i32 + dy) as usize;
                let mut x = x0;
                while x < x1 {
                    let rx = (x as i32 + dx) as usize;
                    sad += (prev[y * w + x] as i32 - cur[ry * w + rx] as i32).unsigned_abs() as u64;
                    n += 1;
                    x += step;
                }
                y += step;
            }
            let score = sad * 1024 / n.max(1) + ((dx - cx).abs() + (dy - cy).abs()) as u64;
            if score < best {
                best = score;
                bd = (dx, dy);
            }
        }
    }
    bd
}

fn estimate(pp: &[u8], pl2: &[u8], pl4: &[u8], cur_y: &[u8], w: usize, h: usize) -> (i32, i32) {
    let cur_l2 = down2(cur_y, w, h);
    let cur_l4 = down2(&cur_l2, w / 2, h / 2);
    let (m4x, m4y) = search(pl4, &cur_l4, w / 4, h / 4, 0, 0, 6, 1);
    let (m2x, m2y) = search(pl2, &cur_l2, w / 2, h / 2, m4x * 2, m4y * 2, 2, 1);
    search(pp, cur_y, w, h, m2x * 2, m2y * 2, 2, 2)
}

/// Dịch + thu phóng một kênh (Y hoặc U/V xen kẽ). `pstep`: số byte mỗi điểm ảnh; `off`: vị trí kênh.
fn warp(src: &[u8], dst: &mut [u8], pw: usize, ph: usize, pstep: usize, off: usize, s: f32, shx: f32, shy: f32) {
    let (cx, cy) = (pw as f32 / 2.0, ph as f32 / 2.0);
    let (maxx, maxy) = ((pw - 1) as f32, (ph - 1) as f32);
    for oy in 0..ph {
        let sy = (cy + (oy as f32 + 0.5 - cy) * s - shy - 0.5).clamp(0.0, maxy);
        let y0 = sy as usize;
        let y1 = (y0 + 1).min(ph - 1);
        let fy = sy - y0 as f32;
        for ox in 0..pw {
            let sx = (cx + (ox as f32 + 0.5 - cx) * s - shx - 0.5).clamp(0.0, maxx);
            let x0 = sx as usize;
            let x1 = (x0 + 1).min(pw - 1);
            let fx = sx - x0 as f32;
            let a = src[(y0 * pw + x0) * pstep + off] as f32;
            let b = src[(y0 * pw + x1) * pstep + off] as f32;
            let c = src[(y1 * pw + x0) * pstep + off] as f32;
            let d = src[(y1 * pw + x1) * pstep + off] as f32;
            let v = (a * (1.0 - fx) + b * fx) * (1.0 - fy) + (c * (1.0 - fx) + d * fx) * fy;
            dst[(oy * pw + ox) * pstep + off] = (v + 0.5) as u8;
        }
    }
}

/// Chuyển động giữa khung trước và khung hiện tại (làm tuần tự từng khung, giữ kim tự tháp của khung trước).
struct Motion {
    prev_y: Vec<u8>,
    prev_l2: Vec<u8>,
    prev_l4: Vec<u8>,
    has_prev: bool,
}

impl Motion {
    fn new() -> Motion {
        Motion { prev_y: Vec::new(), prev_l2: Vec::new(), prev_l4: Vec::new(), has_prev: false }
    }

    /// (mx,my): cur(x+mx,y+my) ≈ prev(x,y), tức nội dung dịch +mx,+my. Khung đầu và cảnh cắt đột ngột trả (0,0).
    fn step(&mut self, cur_y: &[u8], w: usize, h: usize) -> (i32, i32) {
        let mut r = (0, 0);
        if self.has_prev {
            let (mx, my) = estimate(&self.prev_y, &self.prev_l2, &self.prev_l4, cur_y, w, h);
            if (mx.abs() as usize) <= w / 4 && (my.abs() as usize) <= h / 4 {
                r = (mx, my);
            }
        }
        self.prev_y = cur_y.to_vec();
        self.prev_l2 = down2(&self.prev_y, w, h);
        self.prev_l4 = down2(&self.prev_l2, w / 2, h / 2);
        self.has_prev = true;
        r
    }
}

/// Làm mượt chuỗi bằng lọc Gauss hai chiều (cắt ở hai đầu, chuẩn hoá trọng số).
fn smooth_path(c: &[f32], sigma: f32) -> Vec<f32> {
    let n = c.len();
    let r = (sigma * 3.0).ceil() as isize;
    (0..n)
        .map(|i| {
            let mut s = 0f32;
            let mut ws = 0f32;
            for k in -r..=r {
                let j = i as isize + k;
                if j < 0 || j >= n as isize {
                    continue;
                }
                let w = (-((k * k) as f32) / (2.0 * sigma * sigma)).exp();
                s += w * c[j as usize];
                ws += w;
            }
            s / ws.max(1e-6)
        })
        .collect()
}

// ---------------------------------------------------------------- giải mã

struct VInfo {
    fps: f32,
    dur_us: i64,
    rot: i32,
    mime: String,
}

struct Dec {
    codec: *mut AMediaCodec,
    ex: *mut AMediaExtractor,
    _file: std::fs::File,
    in_eos: bool,
    // vùng hiển thị và bố cục bộ đệm đầu ra (lấy từ định dạng đầu ra của bộ giải mã)
    w: usize,
    h: usize,
    stride: usize,
    sliceh: usize,
    cl: usize,
    ct: usize,
    cfmt: i32,
}

impl Drop for Dec {
    fn drop(&mut self) {
        unsafe {
            if !self.codec.is_null() {
                AMediaCodec_stop(self.codec);
                AMediaCodec_delete(self.codec);
            }
            if !self.ex.is_null() {
                AMediaExtractor_delete(self.ex);
            }
        }
    }
}

impl Dec {
    unsafe fn open(path: &Path) -> Result<(Dec, VInfo), String> {
        let (ex, _t, f, file) = open_extractor(path, "video/")?;
        let geti = |k: &str| -> Option<i32> {
            let mut v = 0i32;
            if AMediaFormat_getInt32(f, cs(k).as_ptr(), &mut v) {
                Some(v)
            } else {
                None
            }
        };
        let mime = mime_of(f);
        let (w0, h0) = (geti("width").unwrap_or(0), geti("height").unwrap_or(0));
        let fps = geti("frame-rate").unwrap_or(30).max(1) as f32;
        let rot = geti("rotation-degrees").unwrap_or(-1);
        let mut dur_us = 0i64;
        AMediaFormat_getInt64(f, cs("durationUs").as_ptr(), &mut dur_us);
        let codec = AMediaCodec_createDecoderByType(cs(&mime).as_ptr());
        if codec.is_null() {
            AMediaFormat_delete(f);
            AMediaExtractor_delete(ex);
            return Err(format!("Máy không có bộ giải mã {}", mime));
        }
        AMediaFormat_setInt32(f, cs("color-format").as_ptr(), 21);
        let st = AMediaCodec_configure(codec, f, null_mut(), null_mut(), 0);
        AMediaFormat_delete(f);
        if st != 0 || AMediaCodec_start(codec) != 0 {
            AMediaCodec_delete(codec);
            AMediaExtractor_delete(ex);
            return Err("Cấu hình bộ giải mã video lỗi".to_string());
        }
        let (w, h) = (w0.max(0) as usize, h0.max(0) as usize);
        let d = Dec { codec, ex, _file: file, in_eos: false, w, h, stride: w, sliceh: h, cl: 0, ct: 0, cfmt: 21 };
        Ok((d, VInfo { fps, dur_us, rot, mime }))
    }

    unsafe fn read_format(&mut self) {
        let f = AMediaCodec_getOutputFormat(self.codec);
        if f.is_null() {
            return;
        }
        let geti = |k: &str| -> Option<i32> {
            let mut v = 0i32;
            if AMediaFormat_getInt32(f, cs(k).as_ptr(), &mut v) {
                Some(v)
            } else {
                None
            }
        };
        let width = geti("width").unwrap_or(self.w as i32).max(0) as usize;
        let height = geti("height").unwrap_or(self.h as i32).max(0) as usize;
        self.stride = (geti("stride").unwrap_or(width as i32).max(0) as usize).max(width);
        self.sliceh = (geti("slice-height").unwrap_or(height as i32).max(0) as usize).max(height);
        self.cfmt = geti("color-format").unwrap_or(21);
        match (geti("crop-left"), geti("crop-right"), geti("crop-top"), geti("crop-bottom")) {
            (Some(l), Some(r), Some(t), Some(b)) if r >= l && b >= t => {
                self.cl = l.max(0) as usize;
                self.ct = t.max(0) as usize;
                self.w = (r - l + 1) as usize;
                self.h = (b - t + 1) as usize;
            }
            _ => {
                self.cl = 0;
                self.ct = 0;
                self.w = width;
                self.h = height;
            }
        }
        AMediaFormat_delete(f);
    }

    /// Chép bộ đệm đầu ra (có stride/slice-height, NV12 hoặc I420) thành NV12 đóng gói chặt vw*vh*3/2.
    fn tight(&self, buf: &[u8]) -> Result<Vec<u8>, String> {
        let (vw, vh, st, sl) = (self.w, self.h, self.stride, self.sliceh);
        if vw == 0 || vh == 0 || vw % 2 != 0 || vh % 2 != 0 || st < vw + self.cl {
            return Err(format!("Khung giải mã {}x{} (stride {}) không hợp lệ", vw, vh, st));
        }
        let mut out = vec![0u8; vw * vh * 3 / 2];
        for y in 0..vh {
            let s = (self.ct + y) * st + self.cl;
            if s + vw > buf.len() {
                return Err("Bộ đệm giải mã ngắn hơn dự kiến".to_string());
            }
            out[y * vw..(y + 1) * vw].copy_from_slice(&buf[s..s + vw]);
        }
        let uv0 = st * sl;
        let base = vw * vh;
        match self.cfmt {
            COLOR_I420 => {
                let (cst, csl) = (st / 2, sl / 2);
                let v0 = uv0 + cst * csl;
                for y in 0..vh / 2 {
                    for x in 0..vw / 2 {
                        let off = (self.ct / 2 + y) * cst + self.cl / 2 + x;
                        let (ui, vi) = (uv0 + off, v0 + off);
                        if vi >= buf.len() {
                            return Err("Bộ đệm giải mã ngắn hơn dự kiến".to_string());
                        }
                        out[base + y * vw + 2 * x] = buf[ui];
                        out[base + y * vw + 2 * x + 1] = buf[vi];
                    }
                }
            }
            _ => {
                for y in 0..vh / 2 {
                    let s = uv0 + (self.ct / 2 + y) * st + self.cl;
                    if s + vw > buf.len() {
                        return Err("Bộ đệm giải mã ngắn hơn dự kiến".to_string());
                    }
                    out[base + y * vw..base + (y + 1) * vw].copy_from_slice(&buf[s..s + vw]);
                }
            }
        }
        Ok(out)
    }

    /// Khung tiếp theo theo thứ tự hiển thị: (NV12 chặt, pts µs); None khi hết.
    unsafe fn next(&mut self, deadline: Instant) -> Result<Option<(Vec<u8>, i64)>, String> {
        let mut idle = 0u32;
        loop {
            let mut busy = false;
            if !self.in_eos {
                let idx = AMediaCodec_dequeueInputBuffer(self.codec, 0);
                if idx >= 0 {
                    busy = true;
                    let mut cap = 0usize;
                    let p = AMediaCodec_getInputBuffer(self.codec, idx as usize, &mut cap);
                    let n = if p.is_null() { -1 } else { AMediaExtractor_readSampleData(self.ex, p, cap) };
                    if n < 0 {
                        AMediaCodec_queueInputBuffer(self.codec, idx as usize, 0, 0, 0, FLAG_EOS);
                        self.in_eos = true;
                    } else {
                        let t = AMediaExtractor_getSampleTime(self.ex);
                        AMediaCodec_queueInputBuffer(self.codec, idx as usize, 0, n as usize, t.max(0) as u64, 0);
                        AMediaExtractor_advance(self.ex);
                    }
                }
            }
            let mut info = BufInfo { offset: 0, size: 0, pts: 0, flags: 0 };
            let o = AMediaCodec_dequeueOutputBuffer(self.codec, &mut info, 0);
            if o == -2 {
                busy = true;
                self.read_format();
            } else if o >= 0 {
                busy = true;
                let mut frame: Option<Vec<u8>> = None;
                let mut err: Option<String> = None;
                if info.size > 0 {
                    let mut sz = 0usize;
                    let p = AMediaCodec_getOutputBuffer(self.codec, o as usize, &mut sz);
                    if p.is_null() {
                        err = Some("Bộ đệm giải mã trống".to_string());
                    } else {
                        let off = (info.offset.max(0) as usize).min(sz);
                        let len = (info.size as usize).min(sz - off);
                        let buf = std::slice::from_raw_parts(p.add(off), len);
                        match self.tight(buf) {
                            Ok(v) => frame = Some(v),
                            Err(e) => err = Some(e),
                        }
                    }
                }
                let eos = (info.flags & FLAG_EOS) != 0;
                AMediaCodec_releaseOutputBuffer(self.codec, o as usize, false);
                if let Some(e) = err {
                    return Err(e);
                }
                if let Some(f) = frame {
                    return Ok(Some((f, info.pts)));
                }
                if eos {
                    return Ok(None);
                }
            }
            if Instant::now() > deadline {
                return Err("Giải mã video quá lâu".to_string());
            }
            if busy {
                idle = 0;
            } else {
                idle += 1;
                if idle > 5000 {
                    return Err("Bộ giải mã không trả khung".to_string());
                }
                std::thread::sleep(Duration::from_millis(1));
            }
        }
    }
}

// ---------------------------------------------------------------- mã hóa

struct Out {
    fmt: *mut AMediaFormat,
    frames: Vec<(Vec<u8>, BufInfo)>,
    done: bool,
}

unsafe fn drain(codec: *mut AMediaCodec, out: &mut Out) {
    for _ in 0..64 {
        let mut info = BufInfo { offset: 0, size: 0, pts: 0, flags: 0 };
        let o = AMediaCodec_dequeueOutputBuffer(codec, &mut info, 0);
        if o == -1 {
            break;
        }
        if o == -2 {
            if !out.fmt.is_null() {
                AMediaFormat_delete(out.fmt);
            }
            out.fmt = AMediaCodec_getOutputFormat(codec);
            continue;
        }
        if o < 0 {
            continue;
        }
        let mut sz = 0usize;
        let p = AMediaCodec_getOutputBuffer(codec, o as usize, &mut sz);
        if !p.is_null() && info.size > 0 && (info.flags & FLAG_CONFIG) == 0 {
            let off = (info.offset.max(0) as usize).min(sz);
            let len = (info.size as usize).min(sz - off);
            let d = std::slice::from_raw_parts(p.add(off), len).to_vec();
            let n = d.len() as i32;
            out.frames.push((d, BufInfo { offset: 0, size: n, pts: info.pts, flags: info.flags & 1 }));
        }
        if (info.flags & FLAG_EOS) != 0 {
            out.done = true;
        }
        AMediaCodec_releaseOutputBuffer(codec, o as usize, false);
    }
}

// ---------------------------------------------------------------- quy trình chính

unsafe fn run(src: &Path, dst: &Path, o: &Opts, prog: &mut dyn FnMut(&str, i32)) -> Result<(), String> {
    let t_all = Instant::now() + TOTAL_LIMIT;

    // ---- lượt 1: phân tích chuyển động
    prog("Ổn định video: phân tích", 0);
    let (mut dec, info) = Dec::open(src)?;
    let total_est = if info.dur_us > 0 { ((info.dur_us as f64 / 1e6) * info.fps as f64) as usize } else { 0 };
    let mut mot = Motion::new();
    let mut steps: Vec<(i32, i32)> = Vec::new();
    let mut ptss: Vec<i64> = Vec::new();
    let (mut w, mut h) = (0usize, 0usize);
    while let Some((f, pts)) = dec.next(t_all)? {
        if steps.is_empty() {
            w = dec.w;
            h = dec.h;
            if w < 64 || h < 64 || w % 4 != 0 || h % 4 != 0 {
                return Err(format!("Kích thước {}x{} không hỗ trợ (cần chia hết cho 4)", w, h));
            }
        }
        if dec.w != w || dec.h != h {
            return Err("Kích thước khung đổi giữa chừng".to_string());
        }
        steps.push(mot.step(&f[..w * h], w, h));
        ptss.push(pts);
        if total_est > 0 && steps.len() % 8 == 0 {
            prog("Ổn định video: phân tích", ((steps.len() * 45) / total_est.max(1)).min(45) as i32);
        }
    }
    drop(dec);
    let n = steps.len();
    if n < 4 {
        return Err("Video quá ngắn để ổn định".to_string());
    }
    let span = ptss[n - 1] - ptss[0];
    let fps = if span > 0 { ((n - 1) as f64 * 1e6 / span as f64) as f32 } else { info.fps };
    let fps = fps.clamp(5.0, 120.0);

    // ---- đường đi camera: tích luỹ chuyển động rồi làm mượt hai chiều; khung được dịch về đường đã mượt
    let mut cx = vec![0f32; n];
    let mut cy = vec![0f32; n];
    for i in 1..n {
        cx[i] = cx[i - 1] + steps[i].0 as f32;
        cy[i] = cy[i - 1] + steps[i].1 as f32;
    }
    let sigma = (fps * 0.25).max(2.0);
    let (sx, sy) = (smooth_path(&cx, sigma), smooth_path(&cy, sigma));
    let crop = o.crop.clamp(0.7, 1.0);
    let strength = o.strength.clamp(0.0, 1.0);
    let max_x = ((1.0 - crop) * w as f32 / 2.0).max(0.02 * w as f32);
    let max_y = ((1.0 - crop) * h as f32 / 2.0).max(0.02 * h as f32);
    let shifts: Vec<(f32, f32)> = (0..n).map(|i| ((sx[i] - cx[i]).clamp(-max_x, max_x) * strength, (sy[i] - cy[i]).clamp(-max_y, max_y) * strength)).collect();

    // ---- lượt 2: dịch/phóng khung và mã hóa lại
    prog("Ổn định video: xử lý", 45);
    let src_len = std::fs::metadata(src).map(|m| m.len()).unwrap_or(0);
    let dur_s = (info.dur_us as f64 / 1e6).max(span as f64 / 1e6).max(0.5);
    let kbps = ((src_len as f64 * 8.0 / dur_s / 1000.0) * 1.1).clamp(4000.0, 40000.0) as i32;
    let enc = BufEncoder::new(w as i32, h as i32, fps.round() as i32, kbps, info.mime.contains("hevc"), 1)?;
    let mut out = Out { fmt: null_mut(), frames: Vec::new(), done: false };
    let (mut dec2, _) = Dec::open(src)?;
    let mut i = 0usize;
    let mut last_pts = 0i64;
    while let Some((mut f, pts)) = dec2.next(t_all)? {
        if dec2.w != w || dec2.h != h {
            return Err("Kích thước khung đổi giữa chừng".to_string());
        }
        let (shx, shy) = shifts.get(i).copied().unwrap_or((0.0, 0.0));
        if shx.abs() >= 0.05 || shy.abs() >= 0.05 || crop < 0.999 {
            let s = f.clone();
            warp(&s[..w * h], &mut f[..w * h], w, h, 1, 0, crop, shx, shy);
            let uv = w * h;
            let (cw, ch) = (w / 2, h / 2);
            warp(&s[uv..], &mut f[uv..], cw, ch, 2, 0, crop, shx / 2.0, shy / 2.0);
            warp(&s[uv..], &mut f[uv..], cw, ch, 2, 1, crop, shx / 2.0, shy / 2.0);
        }
        let mut tries = 0u32;
        while !enc.feed(&f, pts) {
            drain(enc.codec, &mut out);
            std::thread::sleep(Duration::from_millis(2));
            tries += 1;
            if tries > 3000 || Instant::now() > t_all {
                return Err("Bộ mã hóa không nhận khung".to_string());
            }
        }
        drain(enc.codec, &mut out);
        last_pts = pts;
        i += 1;
        if i % 8 == 0 {
            prog("Ổn định video: xử lý", 45 + ((i * 50) / n.max(1)).min(50) as i32);
        }
    }
    drop(dec2);
    // kết thúc luồng mã hóa
    let t_end = Instant::now() + Duration::from_secs(10);
    loop {
        let idx = AMediaCodec_dequeueInputBuffer(enc.codec, 2000);
        if idx >= 0 {
            AMediaCodec_queueInputBuffer(enc.codec, idx as usize, 0, 0, last_pts.max(0) as u64, FLAG_EOS);
            break;
        }
        drain(enc.codec, &mut out);
        if Instant::now() > t_end {
            break;
        }
    }
    while !out.done && Instant::now() < t_end {
        drain(enc.codec, &mut out);
        std::thread::sleep(Duration::from_millis(2));
    }
    drop(enc);
    if out.frames.is_empty() || out.fmt.is_null() {
        return Err("Không mã hóa được video".to_string());
    }

    // ---- ghép MP4 (video mới + âm thanh gốc)
    prog("Ổn định video: ghép tệp", 96);
    let file = std::fs::OpenOptions::new().read(true).write(true).create(true).truncate(true).open(dst).map_err(|e| format!("Không tạo được {}: {}", dst.display(), e))?;
    let mux = AMediaMuxer_new(file.as_raw_fd(), 0);
    if mux.is_null() {
        AMediaFormat_delete(out.fmt);
        return Err("Không tạo được muxer".to_string());
    }
    AMediaMuxer_setOrientationHint(mux, if info.rot >= 0 { info.rot } else { o.orient });
    let vi = AMediaMuxer_addTrack(mux, out.fmt);
    let mut audio = open_extractor(src, "audio/").ok();
    let ai: isize = match &audio {
        Some((_, _, af, _)) => AMediaMuxer_addTrack(mux, *af),
        None => -1,
    };
    if vi < 0 || AMediaMuxer_start(mux) != 0 {
        AMediaMuxer_delete(mux);
        AMediaFormat_delete(out.fmt);
        if let Some((ex, _, af, _)) = audio.take() {
            AMediaFormat_delete(af);
            AMediaExtractor_delete(ex);
        }
        return Err(format!("Muxer không chạy được (mã {})", vi));
    }
    for (d, bi) in &out.frames {
        AMediaMuxer_writeSampleData(mux, vi as usize, d.as_ptr(), bi);
    }
    if ai >= 0 {
        if let Some((ex, _, _, _)) = &audio {
            let mut buf = vec![0u8; 1 << 20];
            loop {
                let nb = AMediaExtractor_readSampleData(*ex, buf.as_mut_ptr(), buf.len());
                if nb < 0 {
                    break;
                }
                let t = AMediaExtractor_getSampleTime(*ex);
                let bi = BufInfo { offset: 0, size: nb as i32, pts: t.max(0), flags: 0 };
                AMediaMuxer_writeSampleData(mux, ai as usize, buf.as_ptr(), &bi);
                if !AMediaExtractor_advance(*ex) {
                    break;
                }
            }
        }
    }
    AMediaMuxer_stop(mux);
    AMediaMuxer_delete(mux);
    AMediaFormat_delete(out.fmt);
    if let Some((ex, _, af, _)) = audio.take() {
        AMediaFormat_delete(af);
        AMediaExtractor_delete(ex);
    }
    drop(file);
    prog("Ổn định video: xong", 100);
    Ok(())
}

/// Ổn định tệp video src → dst (MP4 → MP4, giữ âm thanh). Lỗi thì dst có thể dở dang: người gọi tự xoá.
pub fn stabilize_file(src: &Path, dst: &Path, o: &Opts, prog: &mut dyn FnMut(&str, i32)) -> Result<(), String> {
    unsafe { run(src, dst, o, prog) }
}

/// Như `stabilize_file` nhưng vào/ra bằng bộ nhớ (clip của ảnh Live); dùng hai tệp tạm trong `tmp`.
pub fn stabilize_bytes(mp4: &[u8], tmp: &Path, o: &Opts, prog: &mut dyn FnMut(&str, i32)) -> Result<Vec<u8>, String> {
    let _ = std::fs::create_dir_all(tmp);
    let id = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis()).unwrap_or(0);
    let a: PathBuf = tmp.join(format!("vstab_in_{}.mp4", id));
    let b: PathBuf = tmp.join(format!("vstab_out_{}.mp4", id));
    std::fs::write(&a, mp4).map_err(|e| format!("Ghi tệp tạm lỗi: {}", e))?;
    let r = stabilize_file(&a, &b, o, prog).and_then(|_| std::fs::read(&b).map_err(|e| format!("Đọc kết quả lỗi: {}", e)));
    let _ = std::fs::remove_file(&a);
    let _ = std::fs::remove_file(&b);
    r
}
