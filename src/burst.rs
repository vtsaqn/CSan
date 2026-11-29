//! Gộp loạt khung kiểu HDR+ (bản trong miền không gian), tự viết:
//!   1. chọn khung nét nhất làm khung gốc;
//!   2. căn chỉnh các khung còn lại với khung gốc theo khối 16x16 trên kim tự tháp 4 mức
//!      (mức mịn nhất có thêm ước lượng điểm ảnh con);
//!   3. gộp có trọng số: điểm nào lệch quá mức nhiễu (chuyển động, căn sai) thì bị loại.
//! Kết quả là ảnh RGB theo hướng cảm biến (chưa xoay), như `hdr::fuse`.
use image::RgbImage;

const TILE: usize = 16; // cạnh khối căn chỉnh
const LEVELS: usize = 4; // số mức kim tự tháp (1, 1/2, 1/4, 1/8)
const MAX_FRAMES: usize = 8;
const MAX_PIXELS: usize = 20_000_000; // quá lớn thì không gộp (tốn RAM)

struct Plane {
    w: usize,
    h: usize,
    d: Vec<u8>,
}

struct Pyr {
    l: Vec<Plane>,
}

/// Dịch chuyển theo khối ở mức mịn nhất: alt(x + mv) ≈ ref(x).
struct Flow {
    tw: usize,
    th: usize,
    mv: Vec<(f32, f32)>,
    err: Vec<f32>, // sai khác tuyệt đối trung bình mỗi điểm ảnh của khối sau khi căn
}

fn dec(b: &[u8]) -> Result<RgbImage, String> {
    image::load_from_memory(b).map(|i| i.to_rgb8()).map_err(|e| format!("Giải mã JPEG lỗi: {}", e))
}

fn luma(img: &RgbImage) -> Plane {
    let (w, h) = (img.width() as usize, img.height() as usize);
    let mut d = vec![0u8; w * h];
    for (o, px) in d.iter_mut().zip(img.as_raw().chunks_exact(3)) {
        *o = ((77 * px[0] as u32 + 150 * px[1] as u32 + 29 * px[2] as u32) >> 8) as u8;
    }
    Plane { w, h, d }
}

fn down2(p: &Plane) -> Plane {
    let w = (p.w / 2).max(1);
    let h = (p.h / 2).max(1);
    let mut d = vec![0u8; w * h];
    for y in 0..h {
        let ya = (2 * y).min(p.h - 1);
        let yb = (2 * y + 1).min(p.h - 1);
        for x in 0..w {
            let xa = (2 * x).min(p.w - 1);
            let xb = (2 * x + 1).min(p.w - 1);
            let s = p.d[ya * p.w + xa] as u32 + p.d[ya * p.w + xb] as u32 + p.d[yb * p.w + xa] as u32 + p.d[yb * p.w + xb] as u32;
            d[y * w + x] = ((s + 2) >> 2) as u8;
        }
    }
    Plane { w, h, d }
}

fn pyramid(img: &RgbImage) -> Pyr {
    let mut l: Vec<Plane> = Vec::with_capacity(LEVELS);
    l.push(luma(img));
    for i in 1..LEVELS {
        let n = down2(&l[i - 1]);
        l.push(n);
    }
    Pyr { l }
}

/// Độ nét: tổng |gradient| trên mức 1/2, lấy mẫu thưa.
fn sharp(p: &Plane) -> u64 {
    let mut s = 0u64;
    let mut y = 1;
    while y + 1 < p.h {
        let mut x = 1;
        while x + 1 < p.w {
            let i = y * p.w + x;
            let gx = (p.d[i + 1] as i32 - p.d[i - 1] as i32).unsigned_abs();
            let gy = (p.d[i + p.w] as i32 - p.d[i - p.w] as i32).unsigned_abs();
            s += (gx + gy) as u64;
            x += 2;
        }
        y += 2;
    }
    s
}

fn pick_base(p: &[Pyr]) -> usize {
    let mut best = (0u64, 0usize);
    for (i, py) in p.iter().enumerate() {
        let s = sharp(&py.l[1]);
        if s > best.0 {
            best = (s, i);
        }
    }
    best.1
}

fn fits(pw: usize, ph: usize, x0: usize, y0: usize, x1: usize, y1: usize, cx: i32, cy: i32) -> bool {
    x0 as i32 + cx >= 0 && x1 as i32 + cx <= pw as i32 && y0 as i32 + cy >= 0 && y1 as i32 + cy <= ph as i32
}

/// Tổng |khác biệt| của khối (x0..x1, y0..y1) với khối cùng kích thước dịch (cx, cy); thoát sớm khi vượt `limit`.
fn sad(r: &Plane, a: &Plane, x0: usize, y0: usize, x1: usize, y1: usize, cx: i32, cy: i32, limit: u32) -> u32 {
    let n = x1 - x0;
    let ax0 = (x0 as i32 + cx) as usize;
    let mut s = 0u32;
    for y in y0..y1 {
        let ay = (y as i32 + cy) as usize;
        let ro = &r.d[y * r.w + x0..y * r.w + x1];
        let ao = &a.d[ay * a.w + ax0..ay * a.w + ax0 + n];
        for k in 0..n {
            s += (ro[k] as i32 - ao[k] as i32).unsigned_abs();
        }
        if s >= limit {
            return s;
        }
    }
    s
}

/// Đỉnh parabol đi qua (-1, m), (0, c), (1, p), giới hạn ±0,5.
fn para(m: f32, c: f32, p: f32) -> f32 {
    let d = m - 2.0 * c + p;
    if d > 1e-3 {
        (0.5 * (m - p) / d).clamp(-0.5, 0.5)
    } else {
        0.0
    }
}

/// Căn `ap` vào `rp`: tìm từ mức thô (1/8) xuống mức mịn, bán kính tìm [1, 2, 2, 4] cho mức 0..3.
/// Dịch tối đa phục hồi được ~45 điểm ảnh ở độ phân giải đầy đủ.
fn align(rp: &Pyr, ap: &Pyr) -> Flow {
    const RAD: [i32; LEVELS] = [1, 2, 2, 4];
    let mut prev: Option<(usize, usize, Vec<(i32, i32)>)> = None;
    let mut out = Flow { tw: 1, th: 1, mv: vec![(0.0, 0.0)], err: vec![0.0] };
    for lv in (0..LEVELS).rev() {
        let r = &rp.l[lv];
        let a = &ap.l[lv];
        let tw = (r.w + TILE - 1) / TILE;
        let th = (r.h + TILE - 1) / TILE;
        let mut mv = vec![(0i32, 0i32); tw * th];
        let mut fl: Vec<(f32, f32)> = if lv == 0 { vec![(0.0, 0.0); tw * th] } else { Vec::new() };
        let mut er: Vec<f32> = if lv == 0 { vec![0.0; tw * th] } else { Vec::new() };
        for ty in 0..th {
            for tx in 0..tw {
                let (x0, y0) = (tx * TILE, ty * TILE);
                let (x1, y1) = ((x0 + TILE).min(r.w), (y0 + TILE).min(r.h));
                let (mut ix, mut iy) = (0i32, 0i32);
                if let Some((ptw, pth, pm)) = prev.as_ref() {
                    let m = pm[(ty / 2).min(*pth - 1) * *ptw + (tx / 2).min(*ptw - 1)];
                    ix = m.0 * 2;
                    iy = m.1 * 2;
                }
                ix = ix.clamp(-(x0 as i32), r.w as i32 - x1 as i32);
                iy = iy.clamp(-(y0 as i32), r.h as i32 - y1 as i32);
                // tâm tìm kiếm trước (thắng khi hoà), rồi các ô lân cận
                let mut best = sad(r, a, x0, y0, x1, y1, ix, iy, u32::MAX);
                let (mut bx, mut by) = (ix, iy);
                let rad = RAD[lv];
                for dy in -rad..=rad {
                    for dx in -rad..=rad {
                        if dx == 0 && dy == 0 {
                            continue;
                        }
                        let (cx, cy) = (ix + dx, iy + dy);
                        if !fits(r.w, r.h, x0, y0, x1, y1, cx, cy) {
                            continue;
                        }
                        let s = sad(r, a, x0, y0, x1, y1, cx, cy, best);
                        if s < best {
                            best = s;
                            bx = cx;
                            by = cy;
                        }
                    }
                }
                mv[ty * tw + tx] = (bx, by);
                if lv == 0 {
                    let s0 = best as f32;
                    let (mut fx, mut fy) = (0.0f32, 0.0f32);
                    if fits(r.w, r.h, x0, y0, x1, y1, bx - 1, by) && fits(r.w, r.h, x0, y0, x1, y1, bx + 1, by) {
                        let sm = sad(r, a, x0, y0, x1, y1, bx - 1, by, u32::MAX) as f32;
                        let sp = sad(r, a, x0, y0, x1, y1, bx + 1, by, u32::MAX) as f32;
                        fx = para(sm, s0, sp);
                    }
                    if fits(r.w, r.h, x0, y0, x1, y1, bx, by - 1) && fits(r.w, r.h, x0, y0, x1, y1, bx, by + 1) {
                        let sm = sad(r, a, x0, y0, x1, y1, bx, by - 1, u32::MAX) as f32;
                        let sp = sad(r, a, x0, y0, x1, y1, bx, by + 1, u32::MAX) as f32;
                        fy = para(sm, s0, sp);
                    }
                    fl[ty * tw + tx] = (bx as f32 + fx, by as f32 + fy);
                    er[ty * tw + tx] = s0 / ((x1 - x0) * (y1 - y0)) as f32;
                }
            }
        }
        if lv == 0 {
            out = Flow { tw, th, mv: fl, err: er };
        }
        prev = Some((tw, th, mv));
    }
    out
}

/// Dịch chuyển và sai số nội suy song tuyến giữa tâm các khối, tại điểm ảnh (x, y).
fn flow_at(f: &Flow, x: f32, y: f32) -> (f32, f32, f32) {
    let gx = ((x - 8.0) / TILE as f32).clamp(0.0, (f.tw - 1) as f32);
    let gy = ((y - 8.0) / TILE as f32).clamp(0.0, (f.th - 1) as f32);
    let x0 = gx as usize;
    let y0 = gy as usize;
    let x1 = (x0 + 1).min(f.tw - 1);
    let y1 = (y0 + 1).min(f.th - 1);
    let (ax, ay) = (gx - x0 as f32, gy - y0 as f32);
    let (w00, w10, w01, w11) = ((1.0 - ax) * (1.0 - ay), ax * (1.0 - ay), (1.0 - ax) * ay, ax * ay);
    let (i00, i10, i01, i11) = (y0 * f.tw + x0, y0 * f.tw + x1, y1 * f.tw + x0, y1 * f.tw + x1);
    let mx = f.mv[i00].0 * w00 + f.mv[i10].0 * w10 + f.mv[i01].0 * w01 + f.mv[i11].0 * w11;
    let my = f.mv[i00].1 * w00 + f.mv[i10].1 * w10 + f.mv[i01].1 * w01 + f.mv[i11].1 * w11;
    let er = f.err[i00] * w00 + f.err[i10] * w10 + f.err[i01] * w01 + f.err[i11] * w11;
    (mx, my, er)
}

fn ad(a: u8, b: u8) -> u32 {
    (a as i32 - b as i32).unsigned_abs()
}

/// Ước lượng độ lệch chuẩn của hiệu hai khung (thước đo cùng loại với trọng số gộp) bằng trung vị: bền với vùng chuyển động.
fn est_sigma(base: &RgbImage, alt: &RgbImage, f: &Flow) -> f32 {
    let (w, h) = (base.width() as usize, base.height() as usize);
    let (br, ar) = (base.as_raw(), alt.as_raw());
    let mut hist = [0u32; 256];
    let mut n = 0u32;
    let mut y = 4;
    while y < h {
        let mut x = 4;
        while x < w {
            let (mx, my, _) = flow_at(f, x as f32, y as f32);
            let sx = ((x as f32 + mx).round() as i32).clamp(0, w as i32 - 1) as usize;
            let sy = ((y as f32 + my).round() as i32).clamp(0, h as i32 - 1) as usize;
            let p = (y * w + x) * 3;
            let q = (sy * w + sx) * 3;
            let d = (ad(br[p], ar[q]) + 2 * ad(br[p + 1], ar[q + 1]) + ad(br[p + 2], ar[q + 2])) / 4;
            hist[d.min(255) as usize] += 1;
            n += 1;
            x += 9;
        }
        y += 9;
    }
    let mut acc = 0u32;
    let mut med = 0usize;
    for (i, c) in hist.iter().enumerate() {
        acc += *c;
        if acc * 2 >= n {
            med = i;
            break;
        }
    }
    (1.4826 * med as f32).clamp(1.0, 40.0)
}

struct Ctx<'a> {
    w: usize,
    h: usize,
    frames: &'a [RgbImage],
    base: usize,
    alts: &'a [usize],
    flows: &'a [Flow],
    sig: &'a [f32],
}

#[derive(Clone, Copy)]
struct Aux {
    ix: i32,
    iy: i32,
    w00: f32,
    w10: f32,
    w01: f32,
    w11: f32,
    conf: f32,
}

/// Gộp các hàng y0.. vào `chunk`. Dịch chuyển tính theo khối 4x4 (nội suy song tuyến giữa các khối căn).
fn merge_rows(c: &Ctx, y0: usize, chunk: &mut [u8]) {
    let (w, h) = (c.w, c.h);
    let (wi, hi) = (w as i32, h as i32);
    let rows = chunk.len() / (w * 3);
    let base = c.frames[c.base].as_raw();
    let na = c.alts.len();
    let mut aux = [Aux { ix: 0, iy: 0, w00: 1.0, w10: 0.0, w01: 0.0, w11: 0.0, conf: 0.0 }; MAX_FRAMES];
    for ry in 0..rows {
        let y = y0 + ry;
        let cy = ((y / 4) * 4 + 2).min(h - 1) as f32;
        let mut bx = 0usize;
        while bx < w {
            let cxf = (bx + 2).min(w - 1) as f32;
            for k in 0..na {
                let (mx, my, er) = flow_at(&c.flows[k], cxf, cy);
                let (fx, fy) = (mx.floor(), my.floor());
                let (ax, ay) = (mx - fx, my - fy);
                let s = c.sig[k];
                aux[k] = Aux {
                    ix: fx as i32,
                    iy: fy as i32,
                    w00: (1.0 - ax) * (1.0 - ay),
                    w10: ax * (1.0 - ay),
                    w01: (1.0 - ax) * ay,
                    w11: ax * ay,
                    conf: ((5.0 * s - er) / (3.0 * s)).clamp(0.0, 1.0),
                };
            }
            let xe = (bx + 4).min(w);
            for x in bx..xe {
                let p = (y * w + x) * 3;
                let rr = [base[p] as f32, base[p + 1] as f32, base[p + 2] as f32];
                let mut acc = rr;
                let mut ws = 1.0f32;
                for k in 0..na {
                    let a = &aux[k];
                    if a.conf <= 0.0 {
                        continue;
                    }
                    let fr = c.frames[c.alts[k]].as_raw();
                    let sx = x as i32 + a.ix;
                    let sy = y as i32 + a.iy;
                    let xa = sx.clamp(0, wi - 1) as usize;
                    let xb = (sx + 1).clamp(0, wi - 1) as usize;
                    let ya = sy.clamp(0, hi - 1) as usize;
                    let yb = (sy + 1).clamp(0, hi - 1) as usize;
                    let p00 = (ya * w + xa) * 3;
                    let p10 = (ya * w + xb) * 3;
                    let p01 = (yb * w + xa) * 3;
                    let p11 = (yb * w + xb) * 3;
                    let mut v = [0f32; 3];
                    for ch in 0..3 {
                        v[ch] = a.w00 * fr[p00 + ch] as f32 + a.w10 * fr[p10 + ch] as f32 + a.w01 * fr[p01 + ch] as f32 + a.w11 * fr[p11 + ch] as f32;
                    }
                    let d = ((v[0] - rr[0]).abs() + 2.0 * (v[1] - rr[1]).abs() + (v[2] - rr[2]).abs()) * 0.25;
                    let s = c.sig[k];
                    let wv = ((5.0 * s - d) / (3.0 * s)).clamp(0.0, 1.0) * a.conf;
                    if wv > 0.0 {
                        acc[0] += wv * v[0];
                        acc[1] += wv * v[1];
                        acc[2] += wv * v[2];
                        ws += wv;
                    }
                }
                let o = (ry * w + x) * 3;
                chunk[o] = (acc[0] / ws + 0.5).min(255.0) as u8;
                chunk[o + 1] = (acc[1] / ws + 0.5).min(255.0) as u8;
                chunk[o + 2] = (acc[2] / ws + 0.5).min(255.0) as u8;
            }
            bx += 4;
        }
    }
}

/// Chạy `f` song song cho từng phần tử, giữ nguyên thứ tự kết quả.
fn par_map<T: Sync, R: Send, F: Fn(&T) -> R + Sync>(items: &[T], f: F) -> Result<Vec<R>, String> {
    let f = &f;
    std::thread::scope(|s| {
        let hs: Vec<_> = items.iter().map(|it| s.spawn(move || f(it))).collect();
        let mut out = Vec::with_capacity(hs.len());
        for h in hs {
            out.push(h.join().map_err(|_| "Luồng xử lý bị lỗi".to_string())?);
        }
        Ok(out)
    })
}

/// Gộp 2..8 ảnh JPEG chụp liên tiếp cùng phơi sáng. Lỗi → người gọi lưu ảnh thường.
pub fn fuse(jpegs: &[Vec<u8>]) -> Result<RgbImage, String> {
    let n = jpegs.len();
    if n < 2 {
        return Err("Cần ít nhất 2 ảnh".to_string());
    }
    if n > MAX_FRAMES {
        return Err(format!("Tối đa {} ảnh", MAX_FRAMES));
    }
    let decoded = par_map(jpegs, |b| dec(b))?;
    let mut frames: Vec<RgbImage> = Vec::with_capacity(n);
    for r in decoded {
        frames.push(r?);
    }
    let (w, h) = frames[0].dimensions();
    if frames.iter().any(|f| f.dimensions() != (w, h)) {
        return Err("Các ảnh khác kích thước".to_string());
    }
    let (w, h) = (w as usize, h as usize);
    if w < 128 || h < 128 {
        return Err("Ảnh quá nhỏ".to_string());
    }
    if w * h > MAX_PIXELS {
        return Err(format!("Ảnh {}x{} quá lớn để gộp", w, h));
    }

    let pyrs = par_map(&frames, |f| pyramid(f))?;
    let base = pick_base(&pyrs);
    let alts: Vec<usize> = (0..n).filter(|&i| i != base).collect();
    let flows = par_map(&alts, |&i| align(&pyrs[base], &pyrs[i]))?;
    drop(pyrs);
    let sig: Vec<f32> = alts.iter().zip(flows.iter()).map(|(&i, f)| est_sigma(&frames[base], &frames[i], f)).collect();

    let ctx = Ctx { w, h, frames: &frames, base, alts: &alts, flows: &flows, sig: &sig };
    let nth = std::thread::available_parallelism().map(|v| v.get()).unwrap_or(2).clamp(1, 4);
    let rows_per = (h + nth - 1) / nth;
    let mut out = vec![0u8; w * h * 3];
    std::thread::scope(|sc| {
        for (bi, chunk) in out.chunks_mut(rows_per * w * 3).enumerate() {
            let c = &ctx;
            let y0 = bi * rows_per;
            sc.spawn(move || merge_rows(c, y0, chunk));
        }
    });
    RgbImage::from_raw(w as u32, h as u32, out).ok_or_else(|| "Tạo ảnh gộp lỗi".to_string())
}
