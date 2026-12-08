//! Ước lượng chuyển động toàn khung (dịch tịnh tiến) của ảnh xem trước, đủ rẻ để chạy mỗi khung trên luồng camera.
//! Dùng cho hiệu ứng "motion blur giả": giao diện làm mờ ảnh xem trước dọc theo vector này.
//! Hai mức: 1/8 độ phân giải nguồn (tìm thô ±5 điểm) rồi 1/2 (tinh chỉnh ±3 điểm), cùng cách tìm SAD với bộ ổn định video.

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

/// (dx,dy) sao cho cur(x+dx,y+dy) ≈ prev(x,y), tìm quanh (cx,cy) bán kính rad, lấy mẫu mỗi `step` điểm.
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
            // phạt nhẹ độ lệch khỏi tâm để cảnh phẳng/nhiễu không tạo vector ảo
            let score = sad * 1024 / n.max(1) + ((dx - cx).abs() + (dy - cy).abs()) as u64 * 2;
            if score < best {
                best = score;
                bd = (dx, dy);
            }
        }
    }
    bd
}

pub struct PMotion {
    prev_h: Vec<u8>,
    prev_q: Vec<u8>,
    hw: usize,
    hh: usize,
    has: bool,
}

impl PMotion {
    pub fn new() -> PMotion {
        PMotion { prev_h: Vec::new(), prev_q: Vec::new(), hw: 0, hh: 0, has: false }
    }

    /// `half`: mặt phẳng Y ở 1/2 độ phân giải (hw x hh, hw và hh chia hết cho 4).
    /// Trả (mx,my) theo điểm ảnh của ảnh 1/2: nội dung dịch (+mx,+my) so với khung trước. Khung đầu/đổi kích thước → (0,0).
    pub fn step(&mut self, half: Vec<u8>, hw: usize, hh: usize) -> (i32, i32) {
        let mut r = (0, 0);
        let q = down2(&down2(&half, hw, hh), hw / 2, hh / 2);
        if self.has && self.hw == hw && self.hh == hh && hw >= 64 && hh >= 64 {
            let (qw, qh) = (hw / 4, hh / 4);
            let (m4x, m4y) = search(&self.prev_q, &q, qw, qh, 0, 0, 5, 1);
            let (mx, my) = search(&self.prev_h, &half, hw, hh, m4x * 4, m4y * 4, 3, 3);
            if (mx.abs() as usize) <= hw / 4 && (my.abs() as usize) <= hh / 4 {
                r = (mx, my);
            }
        }
        self.prev_h = half;
        self.prev_q = q;
        self.hw = hw;
        self.hh = hh;
        self.has = true;
        r
    }
}
