mod cam;
mod cfg;
mod exif;
mod export;
mod burst;
mod dng;
mod nafnet;
mod hdr;
mod heic;
mod level;
mod media;
mod motion;
mod perm;
mod photo;
mod pmotion;
mod portrait;
mod rtmp;
mod server;
mod stream;
mod tik;
mod video;
mod vstab;

use android_activity::AndroidApp;
use winit::platform::android::EventLoopBuilderExtAndroid;
use cfg::Cfg;
use eframe::egui;
use std::path::PathBuf;
use std::sync::atomic::Ordering;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

const CAM_PERM: &str = "android.permission.CAMERA";
const MIC_PERM: &str = "android.permission.RECORD_AUDIO";

#[no_mangle]
fn android_main(app: AndroidApp) {
    android_logger::init_once(android_logger::Config::default().with_max_level(log::LevelFilter::Info).with_tag("csan"));
    let app2 = app.clone();
    let options = eframe::NativeOptions {
        event_loop_builder: Some(Box::new(move |builder| {
            builder.with_android_app(app2);
        })),
        ..Default::default()
    };
    let r = eframe::run_native("CSar", options, Box::new(move |cc| {
            setup_fonts(&cc.egui_ctx);
            Ok(Box::new(App::new(app)))
        }));
    if let Err(e) = r {
        log::error!("run_native: {}", e);
    }
}

/// Font DejaVu có đủ dấu tiếng Việt (font mặc định của egui thiếu nên hiện ô vuông).
fn setup_fonts(ctx: &egui::Context) {
    let mut fonts = egui::FontDefinitions::default();
    fonts.font_data.insert("vn".to_owned(), egui::FontData::from_static(include_bytes!("../assets/DejaVuSans.ttf")).into());
    if let Some(v) = fonts.families.get_mut(&egui::FontFamily::Proportional) {
        v.insert(0, "vn".to_owned());
    }
    if let Some(v) = fonts.families.get_mut(&egui::FontFamily::Monospace) {
        v.push("vn".to_owned());
    }
    ctx.set_fonts(fonts);
}

/// Toàn bộ cài đặt (lưu trong config.txt, cùng tên khoá với app Java khi có).
#[derive(Clone)]
struct Set {
    url: String,
    tok: String,
    ai: i32,
    ai_res: i32,
    perf: bool,
    ifmt: i32,
    iq: i32,
    hdr: i32,
    burst: i32,
    night: i32,
    eis: i32,
    grid: bool,
    vc: i32,
    vres: i32,
    vbr: i32,
    audio: bool,
    ratio: i32,
    vlow: i32,
    stab: bool,
    stabscale: i32,
    stabext: bool,
    lstab: bool,
    vloc: bool,
    flash: i32,
    tm: i32,
    iqh: i32,
    level: bool,
    lc: i32,
    tikd: i32,
    tiks: i32,
    prot: i32,
    exif: bool,
    pres: i32,
    raw: bool,
    mblur: i32,
    lmode: i32,
    /// chế độ chân dung (làm mờ phông, giữ người) và khẩu độ mô phỏng f/1.4–f/16
    portrait: bool,
    pf: f32,
    sturl: String,
    stkey: String,
    stc: i32,
    stbr: i32,
    stfps: i32,
    stres: i32,
    stki: i32,
    stabr: i32,
    strat: i32,
    stflip: bool,
    mode: i32,
    front: bool,
    ss_on: bool,
    ss_str: i32,
    ss_crop: i32,
    ss_smooth: i32,
    ss_port: String,
}

impl Set {
    fn load(c: &Cfg) -> Set {
        Set {
            url: c.str("stabsrv_url", ""),
            tok: c.str("stabsrv_tok", ""),
            ai: c.int("ai", 0) as i32,
            ai_res: c.int("ai_res", 0) as i32,
            perf: c.boolean("perf", false),
            ifmt: c.int("ifmt", 0) as i32,
            iq: c.int("iq", 95) as i32,
            hdr: c.int("hdr", 0) as i32,
            burst: c.int("burst", 0) as i32,
            night: c.int("night", 0) as i32,
            eis: c.int("eis", 0) as i32,
            grid: c.boolean("grid", false),
            vc: c.int("vc", 0) as i32,
            vres: c.int("vres", 0) as i32,
            vbr: c.int("vbr", 16000) as i32,
            audio: c.boolean("audio", true),
            ratio: c.int("ratio", 0) as i32,
            vlow: c.int("vlow", 0) as i32,
            stab: c.boolean("stabsrv", false),
            stabscale: c.int("stabscale", 95) as i32,
            stabext: c.boolean("stabext", true),
            lstab: c.boolean("lstab", false),
            vloc: c.boolean("vloc", false),
            flash: c.int("flash", 0) as i32,
            tm: c.int("tm", 0) as i32,
            iqh: c.int("iqh", 70) as i32,
            level: c.boolean("level", false),
            lc: c.int("lc", 0) as i32,
            tikd: c.int("tikd", 1) as i32,
            tiks: c.int("tiks", 2) as i32,
            prot: c.int("prot", 0) as i32,
            exif: c.boolean("exif", true),
            pres: c.int("pres", 0) as i32,
            raw: c.boolean("raw", false),
            mblur: c.int("mblur", 0) as i32,
            lmode: c.int("lmode", 0) as i32,
            portrait: c.boolean("portrait", false),
            pf: c.str("pf", "2.0").parse::<f32>().unwrap_or(2.0).clamp(portrait::F_MIN, portrait::F_MAX),
            sturl: c.str("sturl", ""),
            stkey: c.str("stkey", ""),
            stc: c.int("stc", 0) as i32,
            stbr: c.int("stbr", 4000) as i32,
            stfps: c.int("stfps", 30) as i32,
            stres: c.int("stres", 1) as i32,
            stki: c.int("stki", 1) as i32,
            stabr: c.int("stabr", 128) as i32,
            // tỉ lệ stream: bản cũ lưu "stori" (0 dọc, 1 ngang, 2 ngang ngược) → đổi sang tỉ lệ + xoay 180°
            strat: if c.map.contains_key("strat") { (c.int("strat", 1) as i32).clamp(0, 6) } else if matches!(c.int("stori", 0), 1 | 2) { 0 } else { 1 },
            stflip: if c.map.contains_key("stflip") { c.boolean("stflip", false) } else { c.int("stori", 0) == 2 },
            mode: (c.int("mode", 0) as i32).clamp(0, 4),
            front: c.boolean("front", false),
            ss_on: c.boolean("ss_on", false),
            ss_str: c.int("ss_str", 50) as i32,
            ss_crop: c.int("ss_crop", 95) as i32,
            ss_smooth: c.int("ss_smooth", 20) as i32,
            ss_port: c.str("ss_port", "7788"),
        }
    }
    fn store(&self, c: &mut Cfg) {
        c.set("stabsrv_url", self.url.trim().to_string());
        c.set("stabsrv_tok", self.tok.trim().to_string());
        let b = |v: bool| (if v { "1" } else { "0" }).to_string();
        c.set("ai", self.ai.to_string());
        c.set("ai_res", self.ai_res.to_string());
        c.set("perf", b(self.perf));
        c.set("ifmt", self.ifmt.to_string());
        c.set("iq", self.iq.to_string());
        c.set("hdr", self.hdr.to_string());
        c.set("burst", self.burst.to_string());
        c.set("night", self.night.to_string());
        c.set("eis", self.eis.to_string());
        c.set("grid", b(self.grid));
        c.set("vc", self.vc.to_string());
        c.set("vres", self.vres.to_string());
        c.set("vbr", self.vbr.to_string());
        c.set("audio", b(self.audio));
        c.set("ratio", self.ratio.to_string());
        c.set("vlow", self.vlow.to_string());
        c.set("stabsrv", b(self.stab));
        c.set("stabscale", self.stabscale.to_string());
        c.set("stabext", b(self.stabext));
        c.set("lstab", b(self.lstab));
        c.set("vloc", b(self.vloc));
        c.set("flash", self.flash.to_string());
        c.set("tm", self.tm.to_string());
        c.set("iqh", self.iqh.to_string());
        c.set("level", b(self.level));
        c.set("lc", self.lc.to_string());
        c.set("tikd", self.tikd.to_string());
        c.set("tiks", self.tiks.to_string());
        c.set("prot", self.prot.to_string());
        c.set("exif", b(self.exif));
        c.set("pres", self.pres.to_string());
        c.set("raw", b(self.raw));
        c.set("mblur", self.mblur.to_string());
        c.set("lmode", self.lmode.to_string());
        c.set("portrait", b(self.portrait));
        c.set("pf", format!("{:.2}", self.pf));
        c.set("sturl", self.sturl.trim().to_string());
        c.set("stkey", self.stkey.trim().to_string());
        c.set("stc", self.stc.to_string());
        c.set("stbr", self.stbr.to_string());
        c.set("stfps", self.stfps.to_string());
        c.set("stres", self.stres.to_string());
        c.set("stki", self.stki.to_string());
        c.set("stabr", self.stabr.to_string());
        c.set("strat", self.strat.to_string());
        c.set("stflip", b(self.stflip));
        c.set("mode", self.mode.to_string());
        c.set("front", b(self.front));
        c.set("ss_on", b(self.ss_on));
        c.set("ss_str", self.ss_str.to_string());
        c.set("ss_crop", self.ss_crop.to_string());
        c.set("ss_smooth", self.ss_smooth.to_string());
        c.set("ss_port", self.ss_port.trim().to_string());
    }
}

const SRATIOS: [(i32, i32); 7] = [(16, 9), (9, 16), (4, 3), (3, 4), (1, 1), (3, 2), (2, 3)];
const SRATIO_NAMES: [&str; 7] = ["16:9", "9:16", "4:3", "3:4", "1:1", "3:2", "2:3"];
const TIMERS: [u64; 3] = [0, 3, 10];
/// số ảnh mỗi loạt khi gộp giảm nhiễu
const BURST_N: usize = 5;
/// số ảnh Live tối đa đang chờ xử lý cùng lúc (chụp liên tiếp)
const LIVE_MAX_PEND: usize = 4;
/// Flash: bật đèn để máy hội tụ AF/WB/ISO/tốc độ (ms)
const FLASH_PRE_MS: u64 = 1500;
/// Flash: tắt đèn trước khi bắn (ms)
const FLASH_DARK_MS: u64 = 250;
/// Flash: thời gian bật đèn khi chụp (ms)
const FLASH_PULSE_MS: u64 = 100;
/// Flash Live: giữ đèn sau khi chụp cho tới hết phần 1,5 s sau của clip (ms)
const FLASH_LIVE_HOLD_MS: u64 = 1900;

/// Các pha của chuỗi chụp có flash; giá trị là lúc kết thúc pha.
#[derive(Clone, Copy)]
enum FlashSeq {
    Pre(Instant),
    Dark(Instant),
    Fire(Instant),
    /// chỉ Live: đèn giữ sáng suốt clip để video đồng nhất
    LiveHold(Instant),
}
const TIKD: [i64; 3] = [15, 30, 60];
const SPD: [f32; 5] = [3.0, 2.0, 1.0, 0.5, 0.25];

/// Ảnh Live đã xuất ra thư viện (DCIM/Csan), mới nhất trước. Android hạn chế đọc: chỉ thấy tệp do chính app tạo.
fn list_live_files() -> Vec<PathBuf> {
    let mut v: Vec<PathBuf> = match std::fs::read_dir("/storage/emulated/0/DCIM/Csan") {
        Ok(rd) => rd
            .filter_map(|e| e.ok())
            .map(|e| e.path())
            .filter(|p| {
                p.file_name().map(|n| n.to_string_lossy().starts_with("LIVE_")).unwrap_or(false)
                    && p.extension().map(|x| x.eq_ignore_ascii_case("jpg")).unwrap_or(false)
            })
            .collect(),
        Err(_) => Vec::new(),
    };
    v.sort();
    v.reverse();
    v.truncate(40);
    v
}

fn fmt_f(f: f32) -> String {
    if f < 10.0 {
        format!("{:.1}", f)
    } else {
        format!("{:.0}", f)
    }
}

/// Ảnh xem trước rất nhỏ rồi làm mờ nhẹ cho phông của chế độ chân dung; phóng lên bằng nội suy song tuyến nên mịn như bị mờ nhiều.
/// `s` = 0..1 (f/16..f/1.4) quyết định mức thu nhỏ (càng mờ càng nhỏ).
fn portrait_blur_small(img: &egui::ColorImage, s: f32) -> egui::ColorImage {
    let [w, h] = img.size;
    let d = ((5.0 + 30.0 * s.max(0.0).powf(1.2)) as usize).clamp(4, 40);
    let (sw, sh) = ((w / d).max(2), (h / d).max(2));
    let mut px = vec![[0u8; 3]; sw * sh];
    for y in 0..sh {
        for x in 0..sw {
            let (mut r, mut g, mut b) = (0u32, 0u32, 0u32);
            for j in 0..3usize {
                for i in 0..3usize {
                    let xx = (x * d + (2 * i + 1) * d / 6).min(w - 1);
                    let yy = (y * d + (2 * j + 1) * d / 6).min(h - 1);
                    let c = img.pixels[yy * w + xx];
                    r += c.r() as u32;
                    g += c.g() as u32;
                    b += c.b() as u32;
                }
            }
            px[y * sw + x] = [(r / 9) as u8, (g / 9) as u8, (b / 9) as u8];
        }
    }
    let mut out = vec![egui::Color32::BLACK; sw * sh];
    for y in 0..sh {
        for x in 0..sw {
            let (mut r, mut g, mut b, mut n) = (0u32, 0u32, 0u32, 0u32);
            for dy in -1i32..=1 {
                for dx in -1i32..=1 {
                    let xx = (x as i32 + dx).clamp(0, sw as i32 - 1) as usize;
                    let yy = (y as i32 + dy).clamp(0, sh as i32 - 1) as usize;
                    let p = px[yy * sw + xx];
                    r += p[0] as u32;
                    g += p[1] as u32;
                    b += p[2] as u32;
                    n += 1;
                }
            }
            out[y * sw + x] = egui::Color32::from_rgb((r / n) as u8, (g / n) as u8, (b / n) as u8);
        }
    }
    egui::ColorImage { size: [sw, sh], pixels: out }
}

/// Lưới tam giác hình elip quanh người (đầu + vai + thân trên), vẽ ảnh nét với độ đục giảm dần ra mép → mép mềm trên phông mờ.
fn portrait_mesh(tex: egui::TextureId, rect: egui::Rect, f: &cam::DispFace) -> egui::Mesh {
    let (w, h) = (rect.width(), rect.height());
    let (fw, fh) = ((f.rect[2] - f.rect[0]).abs() * w, (f.rect[3] - f.rect[1]).abs() * h);
    let s = fw.max(fh).max(1.0);
    let cx = (f.rect[0] + f.rect[2]) * 0.5 * w + rect.left();
    let cy = (f.rect[1] + f.rect[3]) * 0.5 * h + rect.top();
    let (ecx, ecy) = (cx, cy + 1.15 * s);
    let (rx, ry) = (1.45 * s, 2.4 * s);
    let mut mesh = egui::Mesh::with_texture(tex);
    let uv = |p: egui::Pos2| egui::pos2((p.x - rect.left()) / w.max(1.0), (p.y - rect.top()) / h.max(1.0));
    let add = |mesh: &mut egui::Mesh, p: egui::Pos2, a: u8| {
        mesh.vertices.push(egui::epaint::Vertex { pos: p, uv: uv(p), color: egui::Color32::from_white_alpha(a) });
    };
    const SEG: usize = 40;
    let rings: [(f32, u8); 3] = [(0.85, 255), (1.05, 128), (1.3, 0)];
    add(&mut mesh, egui::pos2(ecx, ecy), 255);
    for &(rf, a) in rings.iter() {
        for i in 0..SEG {
            let th = i as f32 / SEG as f32 * std::f32::consts::TAU;
            add(&mut mesh, egui::pos2(ecx + rf * rx * th.cos(), ecy + rf * ry * th.sin()), a);
        }
    }
    for i in 0..SEG {
        let (a, b) = (1 + i as u32, 1 + ((i + 1) % SEG) as u32);
        mesh.indices.extend_from_slice(&[0, a, b]);
    }
    for k in 0..2usize {
        let base0 = 1 + (k * SEG) as u32;
        let base1 = base0 + SEG as u32;
        for i in 0..SEG {
            let n = ((i + 1) % SEG) as u32;
            let i = i as u32;
            mesh.indices.extend_from_slice(&[base0 + i, base1 + i, base1 + n, base0 + i, base1 + n, base0 + n]);
        }
    }
    mesh
}

fn base_name(p: &std::path::Path) -> String {
    p.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default()
}

/// Đưa tệp vào DCIM/Csan và báo kết quả qua `set`.
fn publish_and_report(j: export::Jvm, p: &std::path::Path, label: &str, set: &dyn Fn(&str)) {
    match export::publish(j, p, true) {
        Ok(n) => set(&format!("Đã lưu {} → DCIM/Csan/{}", label, n)),
        Err(e) => set(&format!("Đã lưu {} trong thư mục app ({}); chưa vào thư viện ảnh: {}", label, base_name(p), e)),
    }
}

fn short(s: &str, n: usize) -> String {
    let c: Vec<char> = s.chars().collect();
    if c.len() <= n {
        s.to_string()
    } else {
        let mut o: String = c[..n].iter().collect();
        o.push('…');
        o
    }
}

fn chip(ui: &mut egui::Ui, text: &str, selected: bool) -> egui::Response {
    let fill = if selected { egui::Color32::from_rgb(0, 110, 170) } else { egui::Color32::from_black_alpha(120) };
    ui.add(egui::Button::new(egui::RichText::new(text).color(egui::Color32::WHITE)).fill(fill).rounding(10.0))
}

/// Hạ độ ưu tiên luồng hiện tại (nice 10) để xử lý nền (ghép/AI/lưu) không tranh CPU với camera và giao diện;
/// luồng con tạo sau đó kế thừa mức này.
fn lower_priority() {
    unsafe {
        libc::setpriority(libc::PRIO_PROCESS, 0, 10);
    }
}

fn fmt_clock(ms: i64) -> String {
    let s = (ms / 1000).max(0);
    format!("{}:{:02}", s / 60, s % 60)
}

struct LivePend {
    jpeg: Option<Vec<u8>>,
    clip: Option<Result<(Vec<u8>, f32, i64), String>>,
    t: Instant,
}

#[derive(Clone)]
struct TikJob {
    speed: f32,
    music: Option<String>,
    start_us: i64,
    seg_us: i64,
}

struct Trim {
    track: media::Track,
    start_ms: i64,
    seg_ms: i64,
    player: Option<media::Player>,
}

struct App {
    droid: AndroidApp,
    dir: PathBuf,
    cfg: Cfg,
    s: Set,
    cam: Option<cam::Camera>,
    front: bool,
    mode: u8,
    open_err: Option<String>,
    perm_asked: bool,
    last_check: Instant,
    last_sync: Instant,
    tex: Option<egui::TextureHandle>,
    last_seq: u64,
    status: Arc<Mutex<String>>,
    settings_open: bool,
    hdr_buf: Option<(Vec<Vec<u8>>, Instant)>,
    burst_buf: Option<(Vec<Vec<u8>>, Instant)>,
    perf_t: Instant,
    perf_frames: u32,
    perf_upd_us: u64,
    perf_seq: u64,
    /// mốc tên gốc của các lần chụp JPEG+RAW chưa lưu (JPEG và DNG lấy riêng hai hàng để trùng tên)
    stamp_jpg: std::cell::RefCell<std::collections::VecDeque<u128>>,
    stamp_dng: std::cell::RefCell<std::collections::VecDeque<u128>>,
    /// vector chuyển động xem trước đã làm mượt (điểm ảnh ảnh xem trước mỗi khung) cho motion blur giả
    mv_s: (f32, f32),
    /// thanh khẩu độ (chân dung) đang mở
    ap_open: bool,
    /// ảnh xem trước thu nhỏ + làm mờ cho phông của chế độ chân dung
    tex_blur: Option<egui::TextureHandle>,
    /// khuôn mặt lúc bấm chụp (theo thứ tự chụp) để làm mờ phông sau khi JPEG về
    portrait_jobs: std::cell::RefCell<std::collections::VecDeque<portrait::Job>>,
    af_face_t: Instant,
    face_lost_at: Option<Instant>,
    af_by_face: bool,
    flash_live: bool,
    flash_seq: Option<FlashSeq>,
    user_torch: bool,
    timer_end: Option<Instant>,
    focus_ring: Option<(egui::Pos2, Instant)>,
    level: Option<level::Level>,
    compat: bool,
    live_pend: Vec<LivePend>,
    tracks: Vec<media::Track>,
    zoom_t: f32,
    zoom_c: f32,
    last_zoom_at: Instant,
    device: (String, String),
    hevc_ok: bool,
    br_txt: String,
    st_last_bytes: u64,
    st_last_t: Instant,
    st_kbps: u64,
    top_y: f32,
    bottom_nat: f32,
    last_gap: f32,
    more: bool,
    last_status: String,
    status_at: Instant,
    music_open: bool,
    music_msg: String,
    filter: String,
    sel: Option<media::Track>,
    /// cửa sổ "Ổn định Live Photo đã chụp" và danh sách tệp trong DCIM/Csan
    lsw_open: bool,
    lsw_files: Vec<PathBuf>,
    tik_start_ms: i64,
    tik_seg_ms: i64,
    player: Option<media::Player>,
    tik_job: Option<TikJob>,
    tik_limit: Option<Duration>,
    trim: Option<Trim>,
    /// đổi camera lúc đang quay VIDEO: lưu clip rồi tự quay tiếp bằng camera kia ngay khi mở xong
    resume_rec: bool,
    /// luồng đang mở camera (mở camera lạnh mất 0,3–1,5 s, làm trên luồng giao diện sẽ đứng hình)
    opening: Option<std::thread::JoinHandle<Result<cam::Camera, String>>>,
    /// cấu hình đổi trong lúc đang mở → bỏ camera vừa mở, mở lại
    open_stale: bool,
    /// thời gian lệnh chụp gần nhất (µs) — hiện ở bảng hiệu năng
    last_shoot_us: u64,
}

impl App {
    fn new(droid: AndroidApp) -> App {
        let dir: PathBuf = droid
            .external_data_path()
            .map(|p| PathBuf::from(p.as_path()))
            .or_else(|| droid.internal_data_path().map(|p| PathBuf::from(p.as_path())))
            .unwrap_or_else(|| PathBuf::from("."));
        let cfg = Cfg::load(&dir);
        let s = Set::load(&cfg);
        let mode0 = s.mode.clamp(0, 4) as u8;
        let front0 = s.front;
        let device = media::device_names(&droid);
        App {
            droid,
            dir,
            cfg,
            br_txt: s.stbr.to_string(),
            s,
            cam: None,
            front: front0,
            mode: mode0,
            open_err: None,
            perm_asked: false,
            last_check: Instant::now() - Duration::from_secs(10),
            last_sync: Instant::now(),
            tex: None,
            last_seq: 0,
            status: Arc::new(Mutex::new(String::new())),
            settings_open: false,
            hdr_buf: None,
            burst_buf: None,
            perf_t: Instant::now(),
            perf_frames: 0,
            perf_upd_us: 0,
            perf_seq: 0,
            stamp_jpg: Default::default(),
            stamp_dng: Default::default(),
            mv_s: (0.0, 0.0),
            ap_open: false,
            tex_blur: None,
            portrait_jobs: Default::default(),
            af_face_t: Instant::now(),
            face_lost_at: None,
            af_by_face: false,
            flash_live: false,
            flash_seq: None,
            user_torch: false,
            timer_end: None,
            focus_ring: None,
            level: None,
            compat: false,
            live_pend: Vec::new(),
            tracks: Vec::new(),
            zoom_t: 1.0,
            zoom_c: 1.0,
            last_zoom_at: Instant::now(),
            device,
            hevc_ok: stream::codec_supported(true),
            st_last_bytes: 0,
            st_last_t: Instant::now(),
            st_kbps: 0,
            top_y: 60.0,
            bottom_nat: 330.0,
            last_gap: 0.0,
            more: false,
            last_status: String::new(),
            status_at: Instant::now(),
            music_open: false,
            music_msg: String::new(),
            filter: String::new(),
            sel: None,
            lsw_open: false,
            lsw_files: Vec::new(),
            tik_start_ms: 0,
            tik_seg_ms: 15000,
            player: None,
            tik_job: None,
            tik_limit: None,
            trim: None,
            resume_rec: false,
            opening: None,
            open_stale: false,
            last_shoot_us: 0,
        }
    }

    fn is_video(&self) -> bool {
        self.mode >= 2
    }

    fn set_status(&self, m: &str) {
        if let Ok(mut g) = self.status.lock() {
            *g = m.to_string();
        }
    }

    fn save_cfg(&mut self) {
        self.s.store(&mut self.cfg);
        self.cfg.save();
    }

    fn reopen(&mut self) {
        self.zoom_t = 1.0;
        self.zoom_c = 1.0;
        self.cam = None;
        if self.opening.is_some() {
            self.open_stale = true;
        }
        self.open_err = None;
        self.tex = None;
        self.hdr_buf = None;
        self.burst_buf = None;
        self.flash_seq = None;
        self.timer_end = None;
    }

    fn open_opts(&self) -> cam::OpenOpts {
        cam::OpenOpts {
            front: self.front,
            dir: self.dir.clone(),
            video: self.mode == 2 || self.mode == 3,
            wide: self.s.ratio == 1 && !self.s.portrait,
            vres: self.s.vres.clamp(0, 2) as u8,
            vhevc: self.s.vc == 1,
            vbr_kbps: self.s.vbr,
            vfps: 30,
            jpeg_q: self.s.iq.clamp(50, 100) as u8,
            live: self.mode == 1,
            live_hevc: self.s.lc == 1,
            compat: self.compat,
            rot_extra: self.s.prot.clamp(0, 3) * 90,
            pres: self.s.pres.clamp(0, 3) as u8,
            raw: self.s.raw && self.mode == 0 && !self.compat,
            stream: if self.mode == 4 {
                Some(cam::StreamOpts {
                    res: self.s.stres,
                    ratio: SRATIOS[self.s.strat.clamp(0, 6) as usize],
                    flip: self.s.stflip,
                    fps: self.s.stfps,
                    vbr_kbps: self.s.stbr,
                    hevc: self.s.stc == 1 && self.hevc_ok,
                    iframe_s: [1, 2, 4][self.s.stki.clamp(0, 2) as usize],
                })
            } else {
                None
            },
            live_audio: self.mode == 1 && self.s.audio && perm::has(&self.droid, MIC_PERM),
        }
    }

    /// Đẩy cài đặt (EIS, ban đêm, fps) vào camera đang mở.
    fn sync_ctl(&mut self) {
        let s = self.s.clone();
        if let Some(c) = self.cam.as_mut() {
            let luma = c.sh.luma.load(Ordering::Relaxed);
            // Tự động: có độ trễ (hysteresis). Chế độ đêm tăng EV nên khung xem trước sáng lên; nếu tắt ngay khi
            // luma > 70 thì cảnh tối lại → bật → tắt ... mỗi 0,6 s (phơi sáng nhấp nháy, liên tục dựng lại request).
            let auto_night = if c.ctl.night { luma < 120 } else { luma < 70 };
            let night = !c.video && (s.night == 2 || (s.night == 1 && auto_night));
            c.focus_tick();
            let eis = if c.video { s.eis as u8 } else { 0 };
            let low = c.video && s.vlow == 1;
            if night != c.ctl.night || eis != c.ctl.eis || low != c.ctl.low_fps {
                c.ctl.night = night;
                c.ctl.eis = eis;
                c.ctl.low_fps = low;
                let _ = c.apply();
            }
        }
    }

    fn meta_src(&self) -> Option<exif::MetaSrc> {
        self.cam.as_ref().map(|c| exif::MetaSrc {
            sh: c.sh.clone(),
            ev_step: c.info.ev_step,
            phys: c.info.phys,
            zoom: c.ctl.zoom,
            make: self.device.0.clone(),
            model: self.device.1.clone(),
        })
    }

    /// Chụp một ảnh: JPEG, hoặc JPEG + RAW (cùng một lần phơi sáng) khi bật RAW và máy cho phép.
    fn photo_shoot(&self) -> Result<(), String> {
        let r = self.photo_shoot_inner();
        if r.is_ok() && self.s.portrait && self.mode == 0 {
            self.push_portrait_job();
        }
        r
    }

    /// Ghi lại khuôn mặt đang thấy + khẩu độ để làm mờ phông khi JPEG về.
    fn push_portrait_job(&self) {
        if let Some(c) = &self.cam {
            let (faces, down) = c.faces_for_capture();
            let mut q = self.portrait_jobs.borrow_mut();
            q.push_back(portrait::Job { faces, down, fnum: self.s.pf });
            while q.len() > 4 {
                q.pop_front();
            }
        }
    }

    fn photo_shoot_inner(&self) -> Result<(), String> {
        match &self.cam {
            Some(c) => {
                if self.s.raw && c.raw_ok {
                    let r = c.shoot_raw();
                    if r.is_ok() {
                        let st = photo::stamp();
                        for q in [&self.stamp_jpg, &self.stamp_dng] {
                            let mut g = q.borrow_mut();
                            g.push_back(st);
                            while g.len() > 3 {
                                g.pop_front();
                            }
                        }
                    }
                    r
                } else {
                    c.shoot()
                }
            }
            None => Err("Camera chưa mở".to_string()),
        }
    }

    /// Ghi khung RAW thành tệp DNG (luồng nền, ưu tiên thấp) rồi xuất ra thư viện.
    fn spawn_dng(&self, f: cam::RawFrame, m: cam::RawMeta) {
        let sti = match &self.cam {
            Some(c) => c.dng.clone(),
            None => cam::DngStatic::default(),
        };
        let orient = self.cam.as_ref().map(|c| c.info.sensor_ori).unwrap_or(90);
        let jv = export::Jvm::from_app(&self.droid);
        let dir = self.dir.clone();
        let st = self.status.clone();
        let fixed = self.stamp_dng.borrow_mut().pop_front();
        std::thread::spawn(move || {
            lower_priority();
            let set = |m: &str| {
                if let Ok(mut g) = st.lock() {
                    *g = m.to_string();
                }
            };
            let (make, model) = dng::device_names();
            let d = dng::DngIn {
                w: f.w,
                h: f.h,
                data: &f.data,
                cfa: sti.cfa,
                white: sti.white,
                black: sti.black,
                ill1: sti.ill1,
                color1: &sti.color1,
                cal1: &sti.cal1,
                fwd1: &sti.fwd1,
                neutral: &m.neutral,
                make: &make,
                model: &model,
                orientation_deg: orient,
            };
            let _ = std::fs::create_dir_all(&dir);
            let out = dir.join(format!("IMG_{}.dng", fixed.unwrap_or_else(photo::stamp)));
            match dng::write(&out, &d) {
                Ok(_) => publish_and_report(jv, &out, "ảnh RAW", &set),
                Err(e) => set(&format!("Ghi RAW lỗi: {}", e)),
            }
        });
    }

    /// kind: 0 = ảnh đơn, 1 = HDR (3 ảnh), 2 = gộp loạt
    fn spawn_save(&self, jpegs: Vec<Vec<u8>>, kind: u8) {
        let src = self.meta_src();
        let fixed_stamp = if kind == 0 { self.stamp_jpg.borrow_mut().pop_front() } else { None };
        let pjob = if kind == 0 { self.portrait_jobs.borrow_mut().pop_front() } else { None };
        let nmeta = match kind {
            1 => 3,
            2 => jpegs.len(),
            _ => 1,
        };
        let jv = export::Jvm::from_app(&self.droid);
        let cfg = self.cfg.clone();
        let dir = self.dir.clone();
        let st = self.status.clone();
        let rot = self.cam.as_ref().map(|c| c.info.sensor_ori).unwrap_or(90);
        std::thread::spawn(move || {
            lower_priority();
            photo::set_fixed_stamp(fixed_stamp);
            // xử lý nặng (AI/ghép) để lùi lại ~1,5 s sau lúc bấm chụp, tránh tranh tài nguyên với lúc camera đang bận nhất
            if cfg.int("ai", 0) > 0 {
                std::thread::sleep(Duration::from_millis(1500));
            }
            let set = |m: &str| {
                if let Ok(mut g) = st.lock() {
                    *g = m.to_string();
                }
            };
            let mut prog = |m: &str, p: i32| {
                if p >= 0 {
                    set(&format!("{} {}%", m, p));
                } else {
                    set(m);
                }
            };
            let mut jpegs = jpegs;
            if let Some(j) = &pjob {
                if j.faces.is_empty() {
                    prog("Chân dung: không thấy người, lưu ảnh thường", -1);
                } else if !jpegs.is_empty() {
                    prog("Chân dung: làm mờ phông…", -1);
                    match portrait::process_jpeg(&jpegs[0], j) {
                        Ok(b) => jpegs[0] = b,
                        Err(e) => prog(&format!("Chân dung lỗi, lưu ảnh gốc: {}", e), -1),
                    }
                }
            }
            let meta = src.map(|s| s.gather(nmeta)).unwrap_or_default();
            let r = match kind {
                1 => photo::save_hdr(&cfg, &dir, jpegs, rot, &meta, &mut prog),
                2 => photo::save_burst(&cfg, &dir, jpegs, rot, &meta, &mut prog),
                _ => photo::save_jpeg(&cfg, &dir, jpegs.into_iter().next().unwrap_or_default(), rot, &meta, &mut prog),
            };
            match r {
                Ok(p) => publish_and_report(jv, &p, "ảnh", &set),
                Err(e) => set(&format!("Lỗi lưu ảnh: {}", e)),
            }
        });
    }

    fn spawn_live(&self, jpeg: Vec<u8>, clip: Option<(Vec<u8>, f32, i64)>) {
        let src = self.meta_src();
        let pjob = self.portrait_jobs.borrow_mut().pop_front();
        let rot = self.cam.as_ref().map(|c| c.info.sensor_ori).unwrap_or(90);
        let jv = export::Jvm::from_app(&self.droid);
        let cfg = self.cfg.clone();
        let dir = self.dir.clone();
        let st = self.status.clone();
        std::thread::spawn(move || {
            lower_priority();
            let set = |m: &str| {
                if let Ok(mut g) = st.lock() {
                    *g = m.to_string();
                }
            };
            let mut prog = |m: &str, p: i32| {
                if p >= 0 {
                    set(&format!("{} {}%", m, p));
                } else {
                    set(m);
                }
            };
            let mut jpeg = jpeg;
            if let Some(j) = &pjob {
                if j.faces.is_empty() {
                    prog("Chân dung: không thấy người, lưu ảnh thường", -1);
                } else {
                    prog("Chân dung: làm mờ phông…", -1);
                    match portrait::process_jpeg(&jpeg, j) {
                        Ok(b) => jpeg = b,
                        Err(e) => prog(&format!("Chân dung lỗi, lưu ảnh gốc: {}", e), -1),
                    }
                }
            }
            let meta = src.map(|s| s.gather(1)).unwrap_or_default();
            match photo::save_live(&cfg, &dir, jpeg, clip, rot, &meta, &mut prog) {
                Ok(p) => publish_and_report(jv, &p, "ảnh Live", &set),
                Err(e) => set(&format!("Lỗi lưu Live: {}", e)),
            }
        });
    }

    fn spawn_tik(&self, path: PathBuf, job: TikJob) {
        let jv = export::Jvm::from_app(&self.droid);
        let st = self.status.clone();
        let orient = self.cam.as_ref().map(|c| c.info.sensor_ori).unwrap_or(90);
        std::thread::spawn(move || {
            let set = |m: &str| {
                if let Ok(mut g) = st.lock() {
                    *g = m.to_string();
                }
            };
            set("Đang xử lý video TikTok…");
            let stem = path.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
            let dst = path.with_file_name(format!("{}_TT.mp4", stem));
            let music = job.music.as_ref().map(|m| PathBuf::from(m));
            match tik::run(&path, &dst, job.speed, music.as_deref(), job.start_us, job.seg_us, orient) {
                Ok(_) => {
                    let _ = std::fs::remove_file(&path);
                    publish_and_report(jv, &dst, "video TikTok", &set);
                }
                Err(e) => {
                    let _ = std::fs::remove_file(&dst);
                    let msg = format!("Lỗi xử lý TikTok: {}", e);
                    let _ = std::fs::write(path.with_file_name("csan_log.txt"), &msg);
                    publish_and_report(jv, &path, "video gốc", &set);
                    set(&format!("{} (đã lưu video gốc)", msg));
                }
            }
        });
    }

    fn tik_begin(&mut self, sp: f32) {
        let mut fin = TIKD[self.s.tikd.clamp(0, 2) as usize] * 1000;
        if self.sel.is_some() {
            fin = fin.min(self.tik_seg_ms);
        }
        self.tik_limit = Some(Duration::from_millis((fin as f32 * sp) as u64));
        self.tik_job = if self.sel.is_some() || (sp - 1.0).abs() > 0.001 {
            Some(TikJob {
                speed: sp,
                music: self.sel.as_ref().map(|t| t.path.clone()),
                start_us: self.tik_start_ms * 1000,
                seg_us: self.tik_seg_ms * 1000,
            })
        } else {
            None
        };
        if let Some(t) = self.sel.clone() {
            match media::Player::open(&self.droid, &t.path) {
                Some(p) => {
                    p.start_at(self.tik_start_ms, 1.0 / sp);
                    self.player = Some(p);
                }
                None => self.set_status("Không phát được nhạc"),
            }
        }
    }

    fn load_tracks(&mut self) {
        let perms = ["android.permission.READ_MEDIA_AUDIO", "android.permission.READ_EXTERNAL_STORAGE"];
        if !perm::has(&self.droid, perms[0]) && !perm::has(&self.droid, perms[1]) {
            perm::request(&self.droid, &perms);
            self.set_status("Hãy cấp quyền đọc nhạc rồi bấm Làm mới");
        }
        let (t, msg) = media::list_tracks(&self.droid);
        self.tracks = t;
        if self.tracks.is_empty() {
            self.music_msg = format!("Không thấy bài nhạc nào. {}", msg);
            self.set_status(&self.music_msg.clone());
        } else {
            self.music_msg = format!("Tìm thấy {} bài", self.tracks.len());
        }
    }

    fn spawn_publish(&self, path: PathBuf) {
        let jv = export::Jvm::from_app(&self.droid);
        let st = self.status.clone();
        std::thread::spawn(move || {
            let set = |m: &str| {
                if let Ok(mut g) = st.lock() {
                    *g = m.to_string();
                }
            };
            publish_and_report(jv, &path, "video", &set);
        });
    }

    /// Ổn định video vừa quay ngay trên máy (thuật toán của plugin CSar Stab), xuất ra <tên>_stab.mp4.
    fn spawn_vstab(&self, path: PathBuf) {
        let jv = export::Jvm::from_app(&self.droid);
        let cfg = self.cfg.clone();
        let st = self.status.clone();
        let orient = self.cam.as_ref().map(|c| c.info.sensor_ori).unwrap_or(90);
        std::thread::spawn(move || {
            lower_priority();
            let set = |m: &str| {
                if let Ok(mut g) = st.lock() {
                    *g = m.to_string();
                }
            };
            let mut prog = |m: &str, p: i32| {
                if p >= 0 {
                    set(&format!("{} {}%", m, p));
                } else {
                    set(m);
                }
            };
            let stem = path.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
            let dst = path.with_file_name(format!("{}_stab.mp4", stem));
            let o = vstab::Opts { strength: 1.0, crop: (cfg.int("stabscale", 95) as f32 / 100.0).clamp(0.7, 1.0), orient };
            match vstab::stabilize_file(&path, &dst, &o, &mut prog) {
                Ok(_) => {
                    let _ = std::fs::remove_file(&path);
                    publish_and_report(jv, &dst, "video ổn định", &set);
                }
                Err(e) => {
                    let _ = std::fs::remove_file(&dst);
                    set(&format!("Ổn định video lỗi, giữ video gốc: {}", e));
                    publish_and_report(jv, &path, "video gốc", &set);
                }
            }
        });
    }

    /// Nhập lại một ảnh Live đã chụp: tách video, ổn định, ghép lại thành Live Photo mới (<tên>_stab.jpg).
    fn spawn_lstab_file(&self, path: PathBuf) {
        let jv = export::Jvm::from_app(&self.droid);
        let cfg = self.cfg.clone();
        let dir = self.dir.clone();
        let st = self.status.clone();
        let orient = self.cam.as_ref().map(|c| c.info.sensor_ori).unwrap_or(90);
        std::thread::spawn(move || {
            lower_priority();
            let set = |m: &str| {
                if let Ok(mut g) = st.lock() {
                    *g = m.to_string();
                }
            };
            let mut prog = |m: &str, p: i32| {
                if p >= 0 {
                    set(&format!("{} {}%", m, p));
                } else {
                    set(m);
                }
            };
            let bytes = match std::fs::read(&path) {
                Ok(b) => b,
                Err(e) => {
                    set(&format!("Đọc ảnh Live lỗi: {}", e));
                    return;
                }
            };
            let (jpeg, mp4, pre_us) = match motion::split_motion_photo(&bytes) {
                Ok(t) => t,
                Err(e) => {
                    set(&format!("Không tách được video: {}", e));
                    return;
                }
            };
            let o = vstab::Opts { strength: 1.0, crop: (cfg.int("stabscale", 95) as f32 / 100.0).clamp(0.7, 1.0), orient };
            let tmp = cfg.path.parent().map(|p| p.join("tmp")).unwrap_or_else(|| PathBuf::from("tmp"));
            let vid = match vstab::stabilize_bytes(&mp4, &tmp, &o, &mut prog) {
                Ok(v) => v,
                Err(e) => {
                    set(&format!("Ổn định Live lỗi: {}", e));
                    return;
                }
            };
            let merged = match motion::build_motion_photo(&jpeg, &vid, pre_us) {
                Ok(m) => m,
                Err(e) => {
                    set(&format!("Ghép Live lỗi: {}", e));
                    return;
                }
            };
            let stem = path.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
            let _ = std::fs::create_dir_all(&dir);
            let out = dir.join(format!("{}_stab.jpg", stem));
            match std::fs::write(&out, merged) {
                Ok(_) => publish_and_report(jv, &out, "ảnh Live ổn định", &set),
                Err(e) => set(&format!("Ghi ảnh Live lỗi: {}", e)),
            }
        });
    }

    fn spawn_stab(&self, path: PathBuf) {
        let jv = export::Jvm::from_app(&self.droid);
        let cfg = self.cfg.clone();
        let st = self.status.clone();
        std::thread::spawn(move || {
            let set = |m: &str| {
                if let Ok(mut g) = st.lock() {
                    *g = m.to_string();
                }
            };
            let bytes = match std::fs::read(&path) {
                Ok(b) => b,
                Err(e) => {
                    set(&format!("Đọc video lỗi: {}", e));
                    return;
                }
            };
            let mut prog = |m: &str, p: i32| {
                if p >= 0 {
                    set(&format!("{} {}%", m, p));
                } else {
                    set(m);
                }
            };
            match server::stab_process(&cfg, &bytes, 30.0, &mut prog) {
                Ok(b) => {
                    let stem = path.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
                    let o = path.with_file_name(format!("{}_stab.mp4", stem));
                    match std::fs::write(&o, b) {
                        Ok(_) => {
                            let _ = std::fs::remove_file(&path);
                            publish_and_report(jv, &o, "video ổn định", &set);
                        }
                        Err(e) => {
                            set(&format!("Ghi video lỗi: {}", e));
                            publish_and_report(jv, &path, "video gốc", &set);
                        }
                    }
                }
                Err(e) => {
                    set(&format!("Server ổn định lỗi, giữ video gốc: {}", e));
                    publish_and_report(jv, &path, "video gốc", &set);
                }
            }
        });
    }

    fn tick(&mut self) {
        // Chân dung: bật phát hiện khuôn mặt ở camera; khoá AF/AE vào người (giữa hai mắt nếu có); mất người >1,2 s thì trả vùng về tự động
        {
            let want = self.s.portrait && self.mode <= 1;
            if let Some(c) = self.cam.as_mut() {
                c.sh.faces_on.store(want, Ordering::Relaxed);
                if c.face_mode > 0 && c.ctl.faces != want {
                    c.ctl.faces = want;
                    let _ = c.apply();
                    if !want && self.af_by_face {
                        c.clear_af();
                        self.af_by_face = false;
                    }
                }
                if want && c.ctl.faces && !c.tap_focus_active() && self.af_face_t.elapsed() >= Duration::from_millis(250) {
                    self.af_face_t = Instant::now();
                    let lost = self.face_lost_at;
                    match c.best_face_point() {
                        Some((x, y)) => {
                            self.face_lost_at = None;
                            c.set_af_sensor(x, y);
                            self.af_by_face = true;
                        }
                        None => match lost {
                            None => self.face_lost_at = Some(Instant::now()),
                            Some(t) if t.elapsed() > Duration::from_millis(1200) => {
                                if self.af_by_face {
                                    c.clear_af();
                                    self.af_by_face = false;
                                }
                            }
                            _ => {}
                        },
                    }
                }
            }
        }
        // báo cho luồng camera có cần ước lượng chuyển động (motion blur giả) hay không
        if let Some(c) = &self.cam {
            c.sh.mblur_on.store(self.s.mblur > 0, Ordering::Relaxed);
            c.sh.live_mode.store(self.s.lmode.clamp(0, 1) as u32, Ordering::Relaxed);
        }
        // RAW: ghép khung RAW với siêu dữ liệu kết quả chụp rồi ghi DNG ở luồng nền
        let mut raw_jobs: Vec<(cam::RawFrame, cam::RawMeta)> = Vec::new();
        if let Some(c) = &self.cam {
            if let (Ok(mut r), Ok(mut m)) = (c.sh.raws.lock(), c.sh.raw_metas.lock()) {
                while !r.is_empty() && !m.is_empty() {
                    raw_jobs.push((r.remove(0), m.remove(0)));
                }
                // kết quả chụp không về sau 3 s thì ghi với cân bằng trắng mặc định thay vì bỏ khung
                while !r.is_empty() && r[0].t.elapsed() > Duration::from_secs(3) {
                    raw_jobs.push((r.remove(0), cam::RawMeta::default()));
                }
                // siêu dữ liệu mồ côi (khung RAW bị mất) không giữ lại để khỏi lệch cặp về sau
                while m.len() > 2 {
                    m.remove(0);
                }
            }
        }
        for (f, m) in raw_jobs {
            self.spawn_dng(f, m);
        }
        if self.s.perf && self.perf_t.elapsed() >= Duration::from_secs(1) {
            let dt = self.perf_t.elapsed().as_secs_f32().max(0.001);
            let (cam_fps, conv_ms) = match &self.cam {
                Some(c) => {
                    let sq = c.sh.seq.load(std::sync::atomic::Ordering::Relaxed);
                    let d = sq.saturating_sub(self.perf_seq);
                    self.perf_seq = sq;
                    (d as f32 / dt, c.sh.conv_us.load(std::sync::atomic::Ordering::Relaxed) as f32 / 1000.0)
                }
                None => (0.0, 0.0),
            };
            let ui_fps = self.perf_frames as f32 / dt;
            let upd_ms = self.perf_upd_us as f32 / 1000.0 / (self.perf_frames.max(1) as f32);
            self.set_status(&format!("cam {:.0} fps · chuyển ảnh {:.1} ms · UI {:.0} fps · vẽ {:.1} ms · lệnh chụp {:.0} ms", cam_fps, conv_ms, ui_fps, upd_ms, self.last_shoot_us as f32 / 1000.0));
            self.perf_t = Instant::now();
            self.perf_frames = 0;
            self.perf_upd_us = 0;
        }
        // Mở camera chạy trên luồng nền: giao diện không đứng hình trong lúc HAL/bộ mã hóa/âm thanh khởi tạo (đặc biệt lần mở đầu tiên).
        if self.opening.as_ref().map(|h| h.is_finished()).unwrap_or(false) {
            if let Some(h) = self.opening.take() {
                let res = h.join().unwrap_or_else(|_| Err("Luồng mở camera bị lỗi".to_string()));
                if self.open_stale {
                    // cấu hình đã đổi trong lúc mở: bỏ camera này, vòng sau mở lại theo cấu hình mới
                    self.open_stale = false;
                    drop(res);
                } else {
                    match res {
                        Ok(c) => {
                            self.cam = Some(c);
                            self.sync_ctl();
                            if self.resume_rec {
                                self.resume_rec = false;
                                self.toggle_record();
                            }
                        }
                        Err(e) => {
                            if !self.compat {
                                self.compat = true;
                                self.set_status(&format!("Camera lỗi ({}) → thử chế độ tương thích", e));
                            } else {
                                self.resume_rec = false;
                                self.open_err = Some(e);
                            }
                        }
                    }
                }
            }
        }
        // mở camera khi đủ quyền
        if self.cam.is_none() && self.open_err.is_none() && self.opening.is_none() && self.last_check.elapsed() > Duration::from_millis(500) {
            self.last_check = Instant::now();
            if perm::has(&self.droid, CAM_PERM) {
                let o = self.open_opts();
                self.opening = Some(std::thread::spawn(move || cam::Camera::open(o)));
            } else if !self.perm_asked {
                self.perm_asked = true;
                perm::request(&self.droid, &[CAM_PERM, MIC_PERM]);
            }
        }
        if self.cam.as_ref().map(|c| c.is_lost()).unwrap_or(false) {
            self.cam = None;
            self.open_err = Some("Camera bị ngắt".to_string());
        }
        if self.last_sync.elapsed() > Duration::from_millis(600) {
            self.last_sync = Instant::now();
            self.sync_ctl();
        }
        let now = Instant::now();

        // Chuỗi flash 3 pha: (1) bật đèn 1,5 s cho AF/WB/ISO/tốc độ hội tụ → (2) khoá AE/AWB/AF rồi tắt đèn 0,25 s →
        // (3) bật đèn 0,1 s và chụp đúng lúc đó (khung chụp mang FLASH_MODE=TORCH nên đồng bộ với phơi sáng) → nhả khoá.
        // Khoá AE/AWB giữ phơi sáng đã hội tụ khi có đèn, nên lúc bắn lại đúng độ sáng chứ không bị cháy sáng.
        if let Some(seq) = self.flash_seq {
            match seq {
                FlashSeq::Pre(t) if now >= t => {
                    let live = self.flash_live;
                    if let Some(c) = self.cam.as_mut() {
                        c.ctl.ae_lock = true;
                        c.ctl.awb_lock = true;
                        if !live {
                            c.ctl.torch = false;
                        }
                        let _ = c.apply();
                        c.af_lock();
                    }
                    if live {
                        // Live: giữ đèn sáng liên tục (clip 3 s sẽ chứa cả đoạn trước và sau ảnh chính, tắt/bật đèn giữa clip trông rất xấu)
                        self.live_shoot();
                        // kiểu 3 s trước không có phần sau ảnh chính nên chỉ cần giữ đèn thêm một chút
                        let hold = if self.s.lmode == 1 { 400 } else { FLASH_LIVE_HOLD_MS };
                        self.flash_seq = Some(FlashSeq::LiveHold(now + Duration::from_millis(hold)));
                    } else {
                        self.flash_seq = Some(FlashSeq::Dark(now + Duration::from_millis(FLASH_DARK_MS)));
                    }
                }
                FlashSeq::LiveHold(t) if now >= t => {
                    self.flash_end();
                }
                FlashSeq::Dark(t) if now >= t => {
                    if let Some(c) = self.cam.as_mut() {
                        c.ctl.torch = true;
                        let _ = c.apply();
                    }
                    let r = Some(self.photo_shoot());
                    if let Some(Err(e)) = r {
                        self.set_status(&e);
                    }
                    self.flash_seq = Some(FlashSeq::Fire(now + Duration::from_millis(FLASH_PULSE_MS)));
                }
                FlashSeq::Fire(t) if now >= t => {
                    self.flash_end();
                }
                _ => {}
            }
        }

        // hẹn giờ
        if let Some(t) = self.timer_end {
            if now >= t {
                self.timer_end = None;
                self.capture();
            }
        }

        self.poll_stream();

        // thước thăng bằng (gia tốc kế)
        if self.s.level && self.level.is_none() {
            self.level = Some(level::Level::start("zanq.fun.csar"));
        } else if !self.s.level && self.level.is_some() {
            self.level = None;
        }
        // TikTok: tự dừng khi đủ thời lượng
        let el = self.cam.as_ref().and_then(|c| c.rec_elapsed());
        if let (Some(lim), Some(el)) = (self.tik_limit, el) {
            if el >= lim {
                self.toggle_record();
            }
        }

        // ảnh về từ camera
        let shots = self.cam.as_ref().map(|c| c.take_shots()).unwrap_or_default();
        for sh in shots {
            if self.hdr_buf.is_some() {
                let mut done: Option<Vec<Vec<u8>>> = None;
                if let Some((v, _)) = self.hdr_buf.as_mut() {
                    v.push(sh);
                    if v.len() >= 3 {
                        done = Some(std::mem::take(v));
                    }
                }
                if let Some(v) = done {
                    self.hdr_buf = None;
                    self.set_status("HDR: đang ghép ảnh…");
                    self.spawn_save(v, 1);
                }
            } else if self.burst_buf.is_some() {
                let mut done: Option<Vec<Vec<u8>>> = None;
                if let Some((v, _)) = self.burst_buf.as_mut() {
                    v.push(sh);
                    if v.len() >= BURST_N {
                        done = Some(std::mem::take(v));
                    }
                }
                if let Some(v) = done {
                    self.burst_buf = None;
                    self.set_status("Đang gộp loạt ảnh…");
                    self.spawn_save(v, 2);
                }
            } else if !self.live_pend.is_empty() {
                // ảnh JPEG về theo đúng thứ tự bấm: gán cho lần chụp Live đầu tiên còn thiếu ảnh
                if let Some(lp) = self.live_pend.iter_mut().find(|l| l.jpeg.is_none()) {
                    lp.jpeg = Some(sh);
                }
            } else {
                self.spawn_save(vec![sh], 0);
            }
        }
        // Live: clip về từ bộ đệm vòng
        let clips = self.cam.as_ref().map(|c| c.take_clips()).unwrap_or_default();
        for r in clips {
            // clip cũng về theo đúng thứ tự bấm
            if let Some(lp) = self.live_pend.iter_mut().find(|l| l.clip.is_none()) {
                lp.clip = Some(r);
            }
        }
        let mut i = 0;
        while i < self.live_pend.len() {
            let ready = {
                let lp = &self.live_pend[i];
                (lp.jpeg.is_some() && lp.clip.is_some()) || (lp.jpeg.is_some() && lp.t.elapsed() > Duration::from_secs(8))
            };
            if ready {
                let lp = self.live_pend.remove(i);
                let clip = match lp.clip {
                    Some(Ok(c)) => Some(c),
                    Some(Err(e)) => {
                        self.set_status(&format!("Live: {}", e));
                        None
                    }
                    None => None,
                };
                self.spawn_live(lp.jpeg.unwrap_or_default(), clip);
            } else {
                i += 1;
            }
        }
        self.live_pend.retain(|l| l.t.elapsed() <= Duration::from_secs(15));
        let bexp = self.burst_buf.as_ref().map(|(_, t)| t.elapsed() > Duration::from_secs(12)).unwrap_or(false);
        if bexp {
            if let Some((v, _)) = self.burst_buf.take() {
                if v.is_empty() {
                    self.set_status("Chụp loạt: không nhận được ảnh");
                } else if v.len() >= 2 {
                    self.set_status("Chụp loạt: thiếu ảnh, gộp số ảnh đã có");
                    self.spawn_save(v, 2);
                } else {
                    self.set_status("Chụp loạt: thiếu ảnh, lưu ảnh thường");
                    self.spawn_save(v, 0);
                }
            }
        }
        let expired = self.hdr_buf.as_ref().map(|(_, t)| t.elapsed() > Duration::from_secs(9)).unwrap_or(false);
        if expired {
            if let Some((v, _)) = self.hdr_buf.take() {
                if v.is_empty() {
                    self.set_status("HDR: không nhận được ảnh");
                } else {
                    self.set_status("HDR: thiếu ảnh, lưu ảnh thường");
                    let one = v[if v.len() > 1 { 1 } else { 0 }].clone();
                    self.spawn_save(vec![one], 0);
                }
            }
        }
    }

    fn scene_hdr(&self) -> bool {
        match &self.cam {
            Some(c) => {
                let d = c.sh.dark_pm.load(Ordering::Relaxed) as f32 / 1000.0;
                let b = c.sh.bright_pm.load(Ordering::Relaxed) as f32 / 1000.0;
                (d >= 0.12 && b >= 0.05) || (b >= 0.20 && d >= 0.03) || (d >= 0.35 && b >= 0.02)
            }
            None => false,
        }
    }

    /// Chụp một ảnh Live (hàng đợi, mốc cảm biến, clip đối xứng).
    fn live_shoot(&mut self) {
        if self.live_pend.len() >= LIVE_MAX_PEND {
            self.set_status("Đang xử lý các ảnh Live trước, đợi một chút…");
            return;
        }
        let r = match &self.cam {
            Some(c) => {
                if c.live_mark() {
                    let t_s = Instant::now();
                    let r = c.shoot();
                    self.last_shoot_us = t_s.elapsed().as_micros() as u64;
                    if r.is_err() {
                        c.live_unmark();
                    }
                    Some(r)
                } else {
                    None
                }
            }
            None => None,
        };
        match r {
            Some(Ok(_)) => {
                self.live_pend.push(LivePend { jpeg: None, clip: None, t: Instant::now() });
                if self.s.portrait {
                    self.push_portrait_job();
                }
                let n = self.live_pend.len();
                let msg = if n > 1 {
                    format!("Đang chụp Live… ({} ảnh đang xử lý)", n)
                } else if self.s.lmode == 1 {
                    "Đang chụp Live (lưu 3 s trước lúc bấm)…".to_string()
                } else {
                    "Đang chụp Live… giữ yên máy 1,5 giây".to_string()
                };
                self.set_status(&msg);
            }
            Some(Err(e)) => self.set_status(&e),
            None => self.set_status("Live chưa sẵn sàng"),
        }
    }

    /// Kết thúc chuỗi flash: tắt đèn (trừ khi người dùng đang bật đèn pin), nhả khoá AE/AWB/AF.
    fn flash_end(&mut self) {
        self.flash_seq = None;
        self.flash_live = false;
        let keep = self.user_torch;
        if let Some(c) = self.cam.as_mut() {
            c.ctl.torch = keep;
            c.ctl.ae_lock = false;
            c.ctl.awb_lock = false;
            let _ = c.apply();
            c.af_unlock();
        }
    }

    fn capture(&mut self) {
        let (hdr_ok, has_flash, luma) = match &self.cam {
            Some(c) => (c.hdr_ok(), c.info.has_flash, c.sh.luma.load(Ordering::Relaxed)),
            None => {
                self.set_status("Camera chưa mở");
                return;
            }
        };
        if self.flash_seq.is_some() {
            self.set_status("Đang chụp flash, giữ yên máy…");
            return;
        }
        if self.mode == 1 {
            if self.live_pend.len() >= LIVE_MAX_PEND {
                self.set_status("Đang xử lý các ảnh Live trước, đợi một chút…");
                return;
            }
            // Flash cho Live: nhánh này trước đây thoát sớm nên không bao giờ chạy logic flash
            let need_flash = has_flash && (self.s.flash == 2 || (self.s.flash == 1 && luma < 70));
            if need_flash && !self.user_torch {
                if let Some(c) = self.cam.as_mut() {
                    c.ctl.torch = true;
                    let _ = c.apply();
                }
                self.flash_live = true;
                self.flash_seq = Some(FlashSeq::Pre(Instant::now() + Duration::from_millis(FLASH_PRE_MS)));
                self.set_status("Flash Live: bật đèn để đo sáng và lấy nét, giữ yên máy…");
                return;
            }
            self.live_shoot();
            return;
        }
        let hm = if self.s.portrait { 0 } else { self.s.hdr };
        if hm == 2 && !hdr_ok {
            self.set_status("Máy không cho chỉnh phơi sáng nên không chụp HDR được");
        }
        if hdr_ok && (hm == 2 || (hm == 1 && self.scene_hdr())) {
            let r = self.cam.as_ref().map(|c| c.shoot_hdr());
            match r {
                Some(Ok(_)) => {
                    self.hdr_buf = Some((Vec::new(), Instant::now()));
                    self.set_status("HDR: đang chụp 3 ảnh, giữ vững máy…");
                }
                Some(Err(e)) => self.set_status(&e),
                None => {}
            }
            return;
        }
        let bm = if self.s.portrait { 0 } else { self.s.burst };
        let burst_ok = self.cam.as_ref().map(|c| c.burst_ok()).unwrap_or(false);
        let flash_on = has_flash && self.s.flash == 2;
        if burst_ok && !flash_on && (bm == 2 || (bm == 1 && luma < 70)) {
            let r = self.cam.as_ref().map(|c| c.shoot_burst(BURST_N));
            match r {
                Some(Ok(_)) => {
                    self.burst_buf = Some((Vec::new(), Instant::now()));
                    self.set_status(&format!("Đang chụp loạt {} ảnh, giữ vững máy…", BURST_N));
                }
                Some(Err(e)) => self.set_status(&e),
                None => {}
            }
            return;
        }
        let need_flash = has_flash && (self.s.flash == 2 || (self.s.flash == 1 && luma < 70));
        if need_flash && !self.user_torch {
            if let Some(c) = self.cam.as_mut() {
                c.ctl.torch = true;
                let _ = c.apply();
            }
            self.flash_seq = Some(FlashSeq::Pre(Instant::now() + Duration::from_millis(FLASH_PRE_MS)));
            self.set_status("Flash: bật đèn để đo sáng và lấy nét, giữ yên máy…");
            return;
        }
        let r = Some(self.photo_shoot());
        match r {
            Some(Ok(_)) => self.set_status("Đang chụp..."),
            Some(Err(e)) => self.set_status(&e),
            None => {}
        }
    }

    fn on_shutter(&mut self) {
        if self.mode == 4 {
            self.toggle_stream();
        } else if self.is_video() {
            self.toggle_record();
        } else if self.timer_end.is_some() {
            self.timer_end = None;
            self.set_status("Đã huỷ hẹn giờ");
        } else {
            let secs = TIMERS[(self.s.tm.clamp(0, 2)) as usize];
            if secs > 0 {
                self.timer_end = Some(Instant::now() + Duration::from_secs(secs));
            } else {
                self.capture();
            }
        }
    }

    /// Cập nhật tốc độ gửi, phát hiện lỗi từ luồng phát.
    fn poll_stream(&mut self) {
        let stats = self.cam.as_ref().and_then(|c| c.stream_stats());
        let st = match stats {
            Some(s) => s,
            None => return,
        };
        let el = self.st_last_t.elapsed();
        if el >= Duration::from_secs(1) {
            let b = st.vbytes.load(Ordering::Relaxed);
            self.st_kbps = b.saturating_sub(self.st_last_bytes) * 8 / 1000 / el.as_secs().max(1);
            self.st_last_bytes = b;
            self.st_last_t = Instant::now();
        }
        let failed = st.failed.lock().ok().and_then(|g| g.clone());
        if let Some(e) = failed {
            if let Some(c) = self.cam.as_mut() {
                c.stop_stream();
            }
            self.set_status(&format!("Lỗi livestream: {}", e));
            self.reopen();
        }
    }

    fn toggle_stream(&mut self) {
        let streaming = self.cam.as_ref().map(|c| c.is_streaming()).unwrap_or(false);
        if streaming {
            if let Some(c) = self.cam.as_mut() {
                c.stop_stream();
            }
            self.set_status("Đã dừng livestream");
            self.reopen();
            return;
        }
        if self.s.sturl.trim().is_empty() {
            self.set_status("Chưa nhập URL livestream (Cài đặt → Livestream)");
            return;
        }
        let mut audio = self.s.audio;
        if audio && !perm::has(&self.droid, MIC_PERM) {
            perm::request(&self.droid, &[MIC_PERM]);
            audio = false;
            self.set_status("Chưa có quyền micro: phát không tiếng (cấp quyền rồi phát lại)");
        }
        let stab = if self.s.ss_on {
            Some(stream::StabParams {
                port: self.s.ss_port.trim().parse().unwrap_or(7788),
                strength: self.s.ss_str.clamp(0, 100) as u8,
                crop: self.s.ss_crop.clamp(50, 100) as u8,
                smooth: self.s.ss_smooth.clamp(1, 120) as u16,
            })
        } else {
            None
        };
        let p = stream::StreamParams {
            url: self.s.sturl.clone(),
            key: self.s.stkey.clone(),
            hevc: self.s.stc == 1 && self.hevc_ok,
            vbr_kbps: self.s.stbr,
            fps: self.s.stfps,
            abr_kbps: self.s.stabr,
            audio,
            stab,
        };
        let jv = export::Jvm::from_app(&self.droid);
        let r = self.cam.as_mut().map(|c| c.start_stream(p, jv));
        match r {
            Some(Ok(_)) => {
                self.st_last_bytes = 0;
                self.st_last_t = Instant::now();
                self.st_kbps = 0;
                self.set_status("Đang kết nối máy chủ…");
            }
            Some(Err(e)) => self.set_status(&format!("Không phát được: {}", e)),
            None => self.set_status("Camera chưa mở"),
        }
    }

    fn toggle_record(&mut self) {
        let recording = self.cam.as_ref().map(|c| c.rec.is_some() || c.is_streaming()).unwrap_or(false);
        if recording {
            let r = self.cam.as_mut().map(|c| c.stop_rec());
            match r {
                Some(Ok(p)) => {
                    self.set_status(&format!("Đã lưu {}", p.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default()));
                    self.player = None;
                    self.tik_limit = None;
                    if let Some(job) = self.tik_job.take() {
                        self.spawn_tik(p, job);
                    } else if self.s.vloc {
                        self.spawn_vstab(p);
                    } else if self.s.stab && !self.s.url.trim().is_empty() {
                        self.spawn_stab(p);
                    } else {
                        self.spawn_publish(p);
                    }
                }
                Some(Err(e)) => self.set_status(&format!("Lỗi quay: {}", e)),
                None => {}
            }
            self.reopen(); // bộ mã hóa đã dùng xong → mở lại camera
            return;
        }
        let mut audio = self.s.audio;
        if audio && !perm::has(&self.droid, MIC_PERM) {
            perm::request(&self.droid, &[MIC_PERM]);
            audio = false;
            self.set_status("Chưa có quyền micro: quay không tiếng (cấp quyền rồi quay lại)");
        }
        let tik = self.mode == 3;
        let no_mic = tik && self.sel.is_some();
        let sp = SPD[self.s.tiks.clamp(0, 4) as usize];
        let r = self.cam.as_mut().map(|c| c.start_rec(audio && !no_mic));
        match r {
            Some(Ok(_)) => {
                if tik {
                    self.tik_begin(sp);
                }
            }
            Some(Err(e)) => self.set_status(&format!("Không quay được: {}", e)),
            None => self.set_status("Camera chưa mở"),
        }
    }

    fn tap_focus(&mut self, u: f32, v: f32, pos: egui::Pos2) {
        let (rot, front) = match &self.cam {
            Some(c) => (c.info.sensor_ori, self.front),
            None => return,
        };
        let u = if front { 1.0 - u } else { u };
        let (sx, sy) = match rot {
            90 => (v, 1.0 - u),
            270 => (1.0 - v, u),
            180 => (1.0 - u, 1.0 - v),
            _ => (u, v),
        };
        if let Some(c) = self.cam.as_mut() {
            c.focus_at(sx, sy);
        }
        self.focus_ring = Some((pos, Instant::now()));
    }

    fn upload_frame(&mut self, ctx: &egui::Context) {
        if let Some(c) = &self.cam {
            let seq = c.sh.seq.load(Ordering::SeqCst);
            if seq != self.last_seq {
                // lấy bộ đệm điểm ảnh ra khỏi khoá thật nhanh (không chép) để luồng camera không bị chặn
                let mut taken: Option<egui::ColorImage> = None;
                if let Ok(mut f) = c.sh.frame.lock() {
                    if f.w > 0 && f.h > 0 && f.pixels.len() == f.w * f.h {
                        let size = [f.w, f.h];
                        taken = Some(egui::ColorImage { size, pixels: std::mem::take(&mut f.pixels) });
                    }
                }
                if let Some(img) = taken {
                    if self.s.portrait && self.mode <= 1 {
                        let small = portrait_blur_small(&img, portrait::strength(self.s.pf));
                        match &mut self.tex_blur {
                            Some(t) => t.set(small, egui::TextureOptions::LINEAR),
                            None => self.tex_blur = Some(ctx.load_texture("camblur", small, egui::TextureOptions::LINEAR)),
                        }
                    }
                    match &mut self.tex {
                        Some(t) => t.set(img, egui::TextureOptions::LINEAR),
                        None => self.tex = Some(ctx.load_texture("cam", img, egui::TextureOptions::LINEAR)),
                    }
                    self.last_seq = seq;
                }
            }
        }
    }

    /// Đổi camera trước/sau.
    /// - Đang livestream: giữ nguyên bộ mã hóa + kết nối RTMP, chỉ đóng/mở lại camera (hình đứng ~0,5–1 giây, không ngắt luồng).
    /// - Đang quay VIDEO: lưu clip hiện tại rồi tự quay tiếp bằng camera còn lại (ra 2 tệp).
    fn flip_camera(&mut self) {
        if self.opening.is_some() {
            self.set_status("Đang mở camera, đợi một chút…");
            return;
        }
        let streaming = self.cam.as_ref().map(|c| c.is_streaming()).unwrap_or(false);
        let rec_video = self.mode == 2 && self.cam.as_ref().map(|c| c.rec.is_some()).unwrap_or(false);
        self.front = !self.front;
        self.s.front = self.front;
        self.save_cfg();
        self.compat = false;
        if streaming {
            let mut keep = self.cam.as_mut().and_then(|c| c.take_stream_keep());
            self.cam = None;
            self.last_seq = 0;
            self.zoom_t = 1.0;
            self.zoom_c = 1.0;
            let mut res: Result<cam::Camera, String> = Err("chưa mở".to_string());
            for _ in 0..4 {
                res = cam::Camera::open_keep(self.open_opts(), &mut keep);
                if res.is_ok() {
                    break;
                }
                std::thread::sleep(Duration::from_millis(250));
            }
            match res {
                Ok(c) => {
                    self.cam = Some(c);
                    self.sync_ctl();
                    self.set_status("Đã đổi camera, livestream vẫn chạy");
                }
                Err(e) => {
                    // không mở được camera kia → quay lại camera cũ, vẫn giữ luồng
                    self.front = !self.front;
                    self.s.front = self.front;
                    self.save_cfg();
                    let mut back: Result<cam::Camera, String> = Err("chưa mở".to_string());
                    for _ in 0..4 {
                        back = cam::Camera::open_keep(self.open_opts(), &mut keep);
                        if back.is_ok() {
                            break;
                        }
                        std::thread::sleep(Duration::from_millis(250));
                    }
                    match back {
                        Ok(c) => {
                            self.cam = Some(c);
                            self.sync_ctl();
                            self.set_status(&format!("Không đổi được camera ({}) – giữ camera cũ", e));
                        }
                        Err(e2) => {
                            if let Some(k) = keep.take() {
                                k.streamer.stop();
                            }
                            self.open_err = Some(e2.clone());
                            self.set_status(&format!("Livestream dừng: {}", e2));
                        }
                    }
                }
            }
            return;
        }
        if rec_video {
            self.set_status("Đã lưu clip, tiếp tục quay bằng camera kia…");
            self.toggle_record();
            self.resume_rec = true;
            return;
        }
        self.reopen();
    }
}

fn combo(ui: &mut egui::Ui, label: &str, val: &mut i32, items: &[&str]) -> bool {
    let mut ch = false;
    let cur = items[(*val).clamp(0, items.len() as i32 - 1) as usize];
    egui::ComboBox::from_label(label).selected_text(cur).show_ui(ui, |ui| {
        for (i, n) in items.iter().enumerate() {
            if ui.selectable_value(val, i as i32, *n).changed() {
                ch = true;
            }
        }
    });
    ch
}

impl eframe::App for App {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        let t_up = Instant::now();
        self.perf_frames += 1;
        ctx.request_repaint();
        self.tick();
        self.upload_frame(ctx);

        // ---- nền: xem trước phủ kín chiều ngang, đặt ngay dưới thanh trên; phần dư bên dưới do thanh điều khiển lấp ----
        let screen = ctx.screen_rect();
        let mut prev_rect = egui::Rect::NOTHING;
        {
            let bg = ctx.layer_painter(egui::LayerId::background());
            bg.rect_filled(screen, 0.0, egui::Color32::BLACK);
            if let Some(t) = &self.tex {
                let sz = t.size_vec2();
                let h = screen.width() * sz.y / sz.x.max(1.0);
                prev_rect = egui::Rect::from_min_size(egui::pos2(screen.min.x, self.top_y), egui::vec2(screen.width(), h));
                // Motion blur giả: vẽ lại ảnh xem trước nhiều lần lệch dọc theo chuyển động toàn khung; GPU trộn alpha (lớp i có độ đục
                // 1/(i+1) nên kết quả là trung bình đều các lần vẽ), CPU không tốn thêm. Biên lấy mẫu kẹp theo mép nên không viền đen.
                // Chân dung: phông mờ (ảnh nhỏ phóng lên) + người nét (elip mép mềm quanh mỗi khuôn mặt) + khung mặt/mắt/miệng
                let mut portrait_drawn = false;
                if self.s.portrait && self.mode <= 1 {
                    if let (Some(c), Some(tb)) = (&self.cam, &self.tex_blur) {
                        let faces = c.faces_display();
                        if !faces.is_empty() {
                            let full = egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0));
                            bg.image(tb.id(), prev_rect, full, egui::Color32::WHITE);
                            let bgc = bg.with_clip_rect(prev_rect);
                            for f in faces.iter() {
                                bgc.add(egui::Shape::mesh(portrait_mesh(t.id(), prev_rect, f)));
                            }
                            let to = |nx: f32, ny: f32| egui::pos2(prev_rect.left() + nx * prev_rect.width(), prev_rect.top() + ny * prev_rect.height());
                            for f in faces.iter() {
                                bgc.rect_stroke(egui::Rect::from_two_pos(to(f.rect[0], f.rect[1]), to(f.rect[2], f.rect[3])), 6.0, egui::Stroke::new(2.0, egui::Color32::from_rgb(255, 214, 10)));
                                if let Some(e) = f.eyes {
                                    bgc.circle_stroke(to(e[0], e[1]), 5.0, egui::Stroke::new(2.0, egui::Color32::LIGHT_BLUE));
                                    bgc.circle_stroke(to(e[2], e[3]), 5.0, egui::Stroke::new(2.0, egui::Color32::LIGHT_BLUE));
                                }
                                if let Some(m) = f.mouth {
                                    bgc.circle_stroke(to(m[0], m[1]), 5.0, egui::Stroke::new(2.0, egui::Color32::LIGHT_RED));
                                }
                            }
                            portrait_drawn = true;
                        }
                    }
                }
                let mut taps = 1usize;
                let (mut lx, mut ly) = (0.0f32, 0.0f32);
                if self.s.mblur > 0 {
                    if let Some(c) = &self.cam {
                        let a = 0.55f32;
                        let vx = c.sh.mv_x.load(Ordering::Relaxed) as f32;
                        let vy = c.sh.mv_y.load(Ordering::Relaxed) as f32;
                        self.mv_s = (self.mv_s.0 * (1.0 - a) + vx * a, self.mv_s.1 * (1.0 - a) + vy * a);
                    }
                    let k = [0.0f32, 0.5, 1.0, 1.6][self.s.mblur.clamp(0, 3) as usize];
                    let (ax, ay) = (self.mv_s.0 * k, self.mv_s.1 * k);
                    let len = (ax * ax + ay * ay).sqrt();
                    let scr = prev_rect.width() / sz.x.max(1.0);
                    if len * scr >= 2.0 {
                        let m = (80.0 / len).min(1.0);
                        lx = ax * m;
                        ly = ay * m;
                        taps = (((len * m) * scr / 6.0).ceil() as usize + 1).clamp(2, 9);
                    }
                }
                if portrait_drawn {
                    taps = 0;
                }
                for i in 0..taps {
                    let f = if taps > 1 { i as f32 / (taps - 1) as f32 - 0.5 } else { 0.0 };
                    let (ox, oy) = (lx * f / sz.x.max(1.0), ly * f / sz.y.max(1.0));
                    let uv = egui::Rect::from_min_max(egui::pos2(-ox, -oy), egui::pos2(1.0 - ox, 1.0 - oy));
                    let alpha = (255.0 / (i as f32 + 1.0)).round().clamp(1.0, 255.0) as u8;
                    bg.image(t.id(), prev_rect, uv, egui::Color32::from_white_alpha(alpha));
                }
            }
        }
        // phần dư dưới ảnh xem trước; khi ảnh tạm mất (đang mở lại camera) thì giữ giá trị cũ để bố cục không nhảy
        let gap = if prev_rect.width() > 1.0 {
            let g = (screen.max.y - prev_rect.max.y).max(0.0);
            self.last_gap = g;
            g
        } else {
            self.last_gap
        };

        // zoom mượt: chụm 2 ngón / bấm nút chỉ đổi mục tiêu, giá trị thật trượt dần theo từng khung hình
        let zd = ctx.input(|i| i.zoom_delta());
        let dt = ctx.input(|i| i.stable_dt).clamp(0.001, 0.1);
        if let Some(c) = self.cam.as_mut() {
            let maxz = c.info.max_zoom.max(1.0);
            let maxz = if self.s.portrait && self.mode <= 1 { maxz.min(3.0) } else { maxz };
            if (zd - 1.0).abs() > 0.002 {
                self.zoom_t = self.zoom_t * zd;
            }
            self.zoom_t = self.zoom_t.clamp(1.0, maxz);
            let k = 1.0 - (-dt * 10.0).exp();
            let mut nz = self.zoom_c + (self.zoom_t - self.zoom_c) * k;
            if (self.zoom_t - nz).abs() < 0.004 {
                nz = self.zoom_t;
            }
            if (nz - self.zoom_c).abs() > 0.0005 {
                // mỗi set_zoom = một setRepeatingRequest (binder, chặn luồng UI): tối đa ~30 lần/giây, giá trị cuối luôn được áp dụng
                if nz == self.zoom_t || self.last_zoom_at.elapsed() >= Duration::from_millis(33) {
                    self.zoom_c = nz;
                    self.last_zoom_at = Instant::now();
                    c.set_zoom(nz);
                }
            }
        } else {
            self.zoom_t = 1.0;
            self.zoom_c = 1.0;
        }

        let recording = self.cam.as_ref().map(|c| c.rec.is_some()).unwrap_or(false);
        let streaming = self.cam.as_ref().map(|c| c.is_streaming()).unwrap_or(false);
        // đang quay hoặc phát: không cho đổi chế độ/cài đặt làm mở lại camera (sẽ ngắt)
        let busy = recording || streaming;
        let mut s_changed = false;
        let mut reopen = false;

        let top_r = egui::TopBottomPanel::top("top").show(ctx, |ui| {
            ui.add_space(22.0);
            ui.style_mut().text_styles.insert(egui::TextStyle::Button, egui::FontId::proportional(16.8));
            ui.spacing_mut().button_padding = egui::vec2(7.0, 4.0);
            ui.horizontal(|ui| {
                ui.label(egui::RichText::new(format!("CSar {}", env!("CSAN_VERSION"))).strong().size(16.8));
                if ui.button(if self.s.grid { "Lưới ✔" } else { "Lưới" }).clicked() {
                    self.s.grid = !self.s.grid;
                    s_changed = true;
                }
                if ui.button("⚙").clicked() {
                    self.settings_open = !self.settings_open;
                }
            });
            ui.add_space(4.0);
        });
        self.top_y = top_r.response.rect.max.y;

        // ảnh dài (16:9) lấn xuống thanh điều khiển → nền mờ hơn, ẩn hàng tuỳ chọn (mở bằng nút "⋯")
        let overlay = gap < 190.0 && (prev_rect.width() > 1.0 || self.last_gap > 0.0);
        let alpha: u8 = if overlay { 45 } else { 175 };
        let status_now = self.status.lock().map(|g| g.clone()).unwrap_or_default();
        if status_now != self.last_status {
            self.last_status = status_now;
            self.status_at = Instant::now();
        }
        // chiều cao thanh điều khiển luôn cố định → các nút ở cùng vị trí trong mọi chế độ
        let panel_h = gap.max(190.0);
        let bot_r = egui::TopBottomPanel::bottom("bottom")
            .exact_height(panel_h)
            .frame(egui::Frame::none().fill(egui::Color32::from_black_alpha(alpha)).inner_margin(egui::Margin::symmetric(6.0, 4.0)))
            .show(ctx, |ui| {
            ui.with_layout(egui::Layout::bottom_up(egui::Align::Min), |ui| {
            ui.add_space(18.0);
            ui.allocate_ui_with_layout(egui::vec2(ui.available_width(), 92.0), egui::Layout::top_down(egui::Align::Min), |ui| {
            ui.columns(3, |cols| {
                    cols[0].vertical_centered(|ui| {
                        ui.add_space(24.0);
                        let has = self.cam.as_ref().map(|c| c.info.has_flash).unwrap_or(false);
                        if has && chip(ui, "Đèn pin", self.user_torch).clicked() {
                            self.user_torch = !self.user_torch;
                            let t = self.user_torch;
                            if let Some(c) = self.cam.as_mut() {
                                c.ctl.torch = t;
                                let _ = c.apply();
                            }
                        }
                    });
                    cols[1].vertical_centered(|ui| {
                        let (rect, resp) = ui.allocate_exact_size(egui::vec2(84.0, 84.0), egui::Sense::click());
                        let c = rect.center();
                        let painter = ui.painter();
                        if self.is_video() {
                            painter.circle_stroke(c, 38.0, egui::Stroke::new(3.0_f32, egui::Color32::WHITE));
                            if recording {
                                painter.rect_filled(egui::Rect::from_center_size(c, egui::vec2(34.0, 34.0)), 6.0, egui::Color32::RED);
                            } else {
                                painter.circle_filled(c, 30.0, egui::Color32::RED);
                            }
                        } else {
                            painter.circle_stroke(c, 38.0, egui::Stroke::new(3.0_f32, egui::Color32::WHITE));
                            let r = if resp.is_pointer_button_down_on() { 28.0 } else { 32.0 };
                            painter.circle_filled(c, r, egui::Color32::WHITE);
                        }
                        if resp.clicked() {
                            self.on_shutter();
                        }
                    });
                    cols[2].vertical_centered(|ui| {
                        ui.add_space(24.0);
                        let can_flip = !recording || self.mode == 2;
                        if can_flip && ui.button("🔄 Đổi").clicked() {
                            self.flip_camera();
                        }
                    });
                });
            });
            // chế độ Chân dung / Ảnh / Live / Video / TikTok / Stream
            ui.horizontal_wrapped(|ui| {
                ui.add_space(8.0);
                if !busy {
                    if chip(ui, "CHÂN DUNG", self.s.portrait && self.mode <= 1).clicked() {
                        self.s.portrait = !self.s.portrait;
                        if self.s.portrait && self.mode > 1 {
                            self.mode = 0;
                            self.s.mode = 0;
                        }
                        self.portrait_jobs.borrow_mut().clear();
                        self.ap_open = false;
                        s_changed = true;
                        self.compat = false;
                        self.reopen();
                    }
                    for (m, name) in [(0u8, "ẢNH"), (1, "LIVE"), (2, "VIDEO"), (3, "TIKTOK"), (4, "STREAM")] {
                        if chip(ui, name, self.mode == m).clicked() && self.mode != m {
                            self.mode = m;
                            self.s.mode = m as i32;
                            if m > 1 && self.s.portrait {
                                self.s.portrait = false;
                                self.portrait_jobs.borrow_mut().clear();
                            }
                            s_changed = true;
                            self.compat = false;
                            self.reopen();
                        }
                    }
                }
            });
            // thanh zoom
            let mut zt_set: Option<f32> = None;
            if let Some(c) = self.cam.as_mut() {
                let maxz = if self.s.portrait && self.mode <= 1 { c.info.max_zoom.min(3.0) } else { c.info.max_zoom };
                let cur = c.ctl.zoom;
                ui.horizontal(|ui| {
                    ui.add_space(8.0);
                    for z in [1.0f32, 2.0, 3.0, 5.0] {
                        if z > maxz + 0.01 {
                            continue;
                        }
                        let sel = (cur - z).abs() < 0.15;
                        if chip(ui, &format!("{}x", z), sel).clicked() {
                            zt_set = Some(z);
                        }
                    }
                    ui.label(egui::RichText::new(format!("{:.1}x", cur)).color(egui::Color32::WHITE));
                    // Chân dung: nút khẩu độ; bấm thì thanh kéo trượt ra (trái f/1.4 mờ nhất, phải f/16 không mờ)
                    if self.s.portrait && self.mode <= 1 && !busy {
                        let a = ctx.animate_bool_with_time(egui::Id::new("ap_open_anim"), self.ap_open, 0.25);
                        if chip(ui, &format!("ƒ/{}", fmt_f(self.s.pf)), self.ap_open).clicked() {
                            self.ap_open = !self.ap_open;
                        }
                        if a > 0.02 {
                            let mut p = portrait::pos_from_f(self.s.pf);
                            ui.spacing_mut().slider_width = 170.0 * a;
                            if a > 0.5 {
                                ui.label("1.4");
                            }
                            let r = ui.add(egui::Slider::new(&mut p, 0.0..=1.0).show_value(false));
                            if a > 0.5 {
                                ui.label("16");
                            }
                            if r.changed() {
                                self.s.pf = portrait::f_from_pos(p);
                                s_changed = true;
                            }
                        }
                    }
                    if overlay && !busy {
                        if chip(ui, if self.more { "▾ Ẩn" } else { "⋯ Tùy chọn" }, self.more).clicked() {
                            self.more = !self.more;
                        }
                    }
                });
            }
            if let Some(z) = zt_set {
                self.zoom_t = z;
            }
            // hàng tuỳ chọn theo chế độ (luôn nằm ngay trên hàng zoom)
            if !busy && (!overlay || self.more) {
                ui.horizontal(|ui| {
                    ui.add_space(8.0);
                    ui.spacing_mut().item_spacing.x = 4.0;
                    match self.mode {
                        0 | 1 => {
                            let f = ["Tắt", "Tự động", "Bật"];
                            if chip(ui, &format!("⚡ {}", f[self.s.flash.clamp(0, 2) as usize]), false).clicked() {
                                self.s.flash = (self.s.flash + 1) % 3;
                                s_changed = true;
                            }
                            if self.mode == 0 && chip(ui, &format!("HDR {}", f[self.s.hdr.clamp(0, 2) as usize]), false).clicked() {
                                self.s.hdr = (self.s.hdr + 1) % 3;
                                s_changed = true;
                            }
                            if chip(ui, &format!("⏱ {}s", TIMERS[self.s.tm.clamp(0, 2) as usize]), false).clicked() {
                                self.s.tm = (self.s.tm + 1) % 3;
                                s_changed = true;
                            }
                            // hiện megapixel THẬT của ảnh đang chụp (nếu camera đã mở), tránh nhầm với mức đã chọn
                            let pres_lab = match &self.cam {
                                Some(c) => format!("{:.0}MP", c.jsize.0 as f32 * c.jsize.1 as f32 / 1e6),
                                None => ["MAX", "8MP", "4MP", "2MP"][self.s.pres.clamp(0, 3) as usize].to_string(),
                            };
                            if chip(ui, &pres_lab, false).clicked() {
                                self.s.pres = (self.s.pres + 1) % 4;
                                s_changed = true;
                                reopen = true;
                            }
                        }
                        2 => {
                            let e = ["Chống rung: Tắt", "EIS", "EIS+", "OIS"];
                            if chip(ui, e[self.s.eis.clamp(0, 3) as usize], false).clicked() {
                                self.s.eis = (self.s.eis + 1) % 4;
                                s_changed = true;
                            }
                            if chip(ui, ["1080p", "720p", "4K"][self.s.vres.clamp(0, 2) as usize], false).clicked() {
                                self.s.vres = (self.s.vres + 1) % 3;
                                s_changed = true;
                                reopen = true;
                            }
                        }
                        3 => {
                            let label = match &self.sel {
                                Some(t) => format!("♪ {}", short(&t.title, 12)),
                                None => "♪ Chọn nhạc".to_string(),
                            };
                            if chip(ui, &label, self.sel.is_some()).clicked() {
                                self.music_open = true;
                                self.load_tracks();
                            }
                            if chip(ui, &format!("Tốc độ {}", ["3x", "2x", "1x", "0,5x", "0,25x"][self.s.tiks.clamp(0, 4) as usize]), false).clicked() {
                                self.s.tiks = (self.s.tiks + 1) % 5;
                                s_changed = true;
                            }
                            if chip(ui, &format!("{} giây", TIKD[self.s.tikd.clamp(0, 2) as usize]), false).clicked() {
                                self.s.tikd = (self.s.tikd + 1) % 3;
                                s_changed = true;
                            }
                        }
                        _ => {
                            if chip(ui, if self.s.ss_on { "Ổn định: Bật" } else { "Ổn định: Tắt" }, self.s.ss_on).clicked() {
                                self.s.ss_on = !self.s.ss_on;
                                s_changed = true;
                            }
                            if chip(ui, if self.s.stc == 1 { "H.265" } else { "H.264" }, false).clicked() {
                                if self.hevc_ok {
                                    self.s.stc = (self.s.stc + 1) % 2;
                                    s_changed = true;
                                    reopen = true;
                                } else {
                                    self.s.stc = 0;
                                    self.set_status("Máy này không có bộ mã hóa H.265");
                                }
                            }
                            // bitrate chỉ nhập tay trong Cài đặt → bấm nút này để mở Cài đặt
                            if chip(ui, &format!("{}k", self.s.stbr), false).clicked() {
                                self.settings_open = true;
                            }
                            if chip(ui, ["480p", "720p", "1080p"][self.s.stres.clamp(0, 2) as usize], false).clicked() {
                                self.s.stres = (self.s.stres + 1) % 3;
                                s_changed = true;
                                reopen = true;
                            }
                            if chip(ui, SRATIO_NAMES[self.s.strat.clamp(0, 6) as usize], false).clicked() {
                                self.s.strat = (self.s.strat + 1) % 7;
                                s_changed = true;
                                reopen = true;
                            }
                        }
                    }
                    if self.mode != 4 && chip(ui, ["4:3", "16:9"][self.s.ratio.clamp(0, 1) as usize], false).clicked() {
                        self.s.ratio = (self.s.ratio + 1) % 2;
                        s_changed = true;
                        reopen = true;
                    }
                });
            }
            ui.add_space(6.0);
            });
        });
        let _ = bot_r;

        egui::CentralPanel::default().frame(egui::Frame::none()).show(ctx, |ui| {
            if prev_rect.width() > 1.0 {
                let rect = prev_rect;
                let vis = rect.intersect(ui.max_rect());
                let mut tap: Option<(f32, f32, egui::Pos2)> = None;
                if vis.width() > 1.0 && vis.height() > 1.0 {
                    let r = ui.interact(vis, egui::Id::new("preview"), egui::Sense::click());
                    if r.clicked() {
                        if let Some(p) = r.interact_pointer_pos() {
                            tap = Some(((p.x - rect.min.x) / rect.width(), (p.y - rect.min.y) / rect.height(), p));
                        }
                    }
                }
                if let Some((u, v, p)) = tap {
                    self.tap_focus(u, v, p);
                }
                let painter = ui.painter();
                if self.s.grid && rect.width() > 1.0 {
                    let st = egui::Stroke::new(1.0_f32, egui::Color32::from_white_alpha(110));
                    for i in 1..3 {
                        let fx = rect.min.x + rect.width() * i as f32 / 3.0;
                        let fy = rect.min.y + rect.height() * i as f32 / 3.0;
                        painter.line_segment([egui::pos2(fx, rect.min.y), egui::pos2(fx, rect.max.y)], st);
                        painter.line_segment([egui::pos2(rect.min.x, fy), egui::pos2(rect.max.x, fy)], st);
                    }
                }
                if self.s.level {
                    if let Some(l) = &self.level {
                        let (roll, _pitch, flat, x, y) = l.read();
                        let c = rect.center();
                        if flat {
                            let mut off = egui::vec2(-x, y) * 300.0;
                            if off.length() > 60.0 {
                                off = off.normalized() * 60.0;
                            }
                            painter.circle_stroke(c, 60.0, egui::Stroke::new(1.5_f32, egui::Color32::WHITE));
                            let ok = off.length() < 4.0;
                            painter.circle_filled(c + off, 10.0, if ok { egui::Color32::GREEN } else { egui::Color32::YELLOW });
                        } else {
                            let ang = roll.to_radians();
                            let d = egui::vec2(ang.cos(), ang.sin()) * (rect.width() * 0.22);
                            let ok = roll.abs() < 1.0;
                            let col = if ok { egui::Color32::GREEN } else { egui::Color32::WHITE };
                            painter.line_segment([c - d, c + d], egui::Stroke::new(2.5_f32, col));
                            painter.text(c + egui::vec2(0.0, 18.0), egui::Align2::CENTER_TOP, format!("{:.0}°", roll), egui::FontId::proportional(14.0), col);
                        }
                    }
                }
                if let Some((p, t0)) = self.focus_ring {
                    if t0.elapsed() < Duration::from_millis(1000) {
                        painter.circle_stroke(p, 34.0, egui::Stroke::new(2.0_f32, egui::Color32::YELLOW));
                    } else {
                        self.focus_ring = None;
                    }
                }
                // thông báo + thời gian quay: vẽ đè lên ảnh, không chiếm chỗ bố cục
                let mut msg: Option<(String, egui::Color32)> = None;
                if let Some(t0) = self.cam.as_ref().and_then(|c| c.stream_t0()) {
                    let sec = t0.elapsed().as_secs();
                    let stats = self.cam.as_ref().and_then(|c| c.stream_stats());
                    let stab = stats.as_ref().map(|s| s.stab_on.load(Ordering::Relaxed)).unwrap_or(false);
                    let state = stats.as_ref().and_then(|s| s.state.lock().ok().map(|g| g.clone())).unwrap_or_default();
                    let mut t = format!("● LIVE {:02}:{:02} · {} kbps{}", sec / 60, sec % 60, self.st_kbps, if stab { " · ổn định" } else { "" });
                    if state.contains('⚠') || state.starts_with("Đang kết nối") {
                        t.push('\n');
                        t.push_str(&state);
                    }
                    msg = Some((t, egui::Color32::LIGHT_RED));
                } else if let Some(d) = self.cam.as_ref().and_then(|c| c.rec_elapsed()) {
                    let sec = d.as_secs();
                    msg = Some((format!("● {:02}:{:02}", sec / 60, sec % 60), egui::Color32::LIGHT_RED));
                } else if !self.last_status.is_empty() {
                    let life = if self.last_status.chars().count() > 50 { 12 } else { 6 };
                    if self.status_at.elapsed() < Duration::from_secs(life) {
                        msg = Some((self.last_status.clone(), egui::Color32::WHITE));
                    }
                }
                if let Some((text, col)) = msg {
                    let galley = painter.layout(text, egui::FontId::proportional(15.0), col, rect.width() * 0.9);
                    let sz = galley.size();
                    let pos = egui::pos2(rect.center().x - sz.x / 2.0, rect.min.y + 12.0);
                    painter.rect_filled(egui::Rect::from_min_size(pos, sz).expand(6.0), 8.0, egui::Color32::from_black_alpha(150));
                    painter.galley(pos, galley, col);
                }
                if let Some(te) = self.timer_end {
                    let left = te.saturating_duration_since(Instant::now()).as_secs() + 1;
                    painter.text(rect.center(), egui::Align2::CENTER_CENTER, format!("{}", left), egui::FontId::proportional(96.0), egui::Color32::WHITE);
                }
            } else if self.cam.is_none() {
                ui.vertical_centered(|ui| {
                    ui.add_space(60.0);
                    match self.open_err.clone() {
                        Some(e) => {
                            ui.colored_label(egui::Color32::LIGHT_RED, e);
                            if ui.button("Mở lại camera").clicked() {
                                self.open_err = None;
                            }
                        }
                        None => {
                            ui.label("Đang chờ quyền camera...");
                        }
                    }
                });
            }
        });

        // ---- chọn nhạc ----
        let mut pick: Option<media::Track> = None;
        let mut refresh = false;
        let mut mo = self.music_open;
        egui::Window::new("Chọn nhạc").open(&mut mo).show(ctx, |ui| {
            if !self.music_msg.is_empty() {
                ui.label(self.music_msg.clone());
            }
            ui.horizontal(|ui| {
                let r = ui.add(egui::TextEdit::singleline(&mut self.filter).hint_text("Tìm bài hát…"));
                if r.gained_focus() {
                    self.droid.show_soft_input(true);
                }
                if ui.button("Làm mới").clicked() {
                    refresh = true;
                }
            });
            egui::ScrollArea::vertical().max_height(360.0).show(ui, |ui| {
                let f = self.filter.to_lowercase();
                for t in self.tracks.iter() {
                    if !f.is_empty() && !t.title.to_lowercase().contains(&f) && !t.artist.to_lowercase().contains(&f) {
                        continue;
                    }
                    if ui.selectable_label(false, format!("{} – {}  ({})", t.title, t.artist, fmt_clock(t.dur_ms))).clicked() {
                        pick = Some(t.clone());
                    }
                }
            });
        });
        self.music_open = mo;
        if refresh {
            self.load_tracks();
        }
        if let Some(t) = pick {
            let seg = (TIKD[self.s.tikd.clamp(0, 2) as usize] * 1000).min(t.dur_ms.max(1000));
            self.trim = Some(Trim { start_ms: 0, seg_ms: seg, track: t, player: None });
            self.music_open = false;
        }

        // ---- cắt nhạc ----
        if let Some(mut tr) = self.trim.take() {
            let mut open = true;
            let mut done = false;
            let maxd = TIKD[self.s.tikd.clamp(0, 2) as usize] * 1000;
            egui::Window::new("Cắt nhạc").open(&mut open).show(ctx, |ui| {
                ui.label(format!("{} – {}", tr.track.title, tr.track.artist));
                let dur = tr.track.dur_ms.max(2000);
                ui.add(egui::Slider::new(&mut tr.start_ms, 0..=(dur - 1000)).text("Bắt đầu (ms)"));
                let maxseg = maxd.min(dur - tr.start_ms).max(1000);
                tr.seg_ms = tr.seg_ms.clamp(1000, maxseg);
                ui.add(egui::Slider::new(&mut tr.seg_ms, 1000..=maxseg).text("Độ dài (ms)"));
                ui.label(format!("{} → {}", fmt_clock(tr.start_ms), fmt_clock(tr.start_ms + tr.seg_ms)));
                ui.horizontal(|ui| {
                    if ui.button("▶ Nghe thử").clicked() {
                        tr.player = media::Player::open(&self.droid, &tr.track.path);
                        if let Some(p) = &tr.player {
                            p.start_at(tr.start_ms, 1.0);
                        }
                    }
                    if ui.button("■ Dừng").clicked() {
                        tr.player = None;
                    }
                    if ui.button("Dùng đoạn này").clicked() {
                        done = true;
                    }
                });
            });
            if done {
                self.tik_start_ms = tr.start_ms;
                self.tik_seg_ms = tr.seg_ms;
                self.sel = Some(tr.track.clone());
            } else if open {
                self.trim = Some(tr);
            }
        }

        let mut open = self.settings_open;
        egui::Window::new("Cài đặt").open(&mut open).vscroll(true).show(ctx, |ui| {
            ui.label("Server (IP:PORT)");
            let r = ui.add(egui::TextEdit::singleline(&mut self.s.url).hint_text("192.168.1.10:8000"));
            if r.gained_focus() {
                self.droid.show_soft_input(true);
            }
            s_changed |= r.changed();
            ui.label("Token (X-Token)");
            let r = ui.add(egui::TextEdit::singleline(&mut self.s.tok));
            if r.gained_focus() {
                self.droid.show_soft_input(true);
            }
            s_changed |= r.changed();
            ui.separator();
            ui.strong("Ảnh");
            reopen |= combo(ui, "Định dạng", &mut self.s.ifmt, &["JPEG", "PNG", "WebP (lossless)", "HEIC"]);
            reopen |= ui.add(egui::Slider::new(&mut self.s.iq, 50..=100).text("Chất lượng JPEG")).changed();
            s_changed |= ui.add(egui::Slider::new(&mut self.s.iqh, 30..=100).text("Chất lượng HEIC")).changed();
            reopen |= combo(ui, "Mã hóa Live", &mut self.s.lc, &["H.264", "HEVC"]);
            s_changed |= ui.checkbox(&mut self.s.level, "Thước thăng bằng").changed();
            s_changed |= ui.checkbox(&mut self.s.exif, "Ghi thông số chụp vào ảnh (EXIF: máy, mm, ISO, f, EV, tốc độ, flash)").changed();
            reopen |= combo(ui, "Tỉ lệ", &mut self.s.ratio, &["4:3", "16:9"]);
            reopen |= combo(ui, "Độ phân giải ảnh", &mut self.s.pres, &["Tối đa (≤ 20 MP)", "8 MP", "4 MP", "2 MP"]);
            if let Some(c) = &self.cam {
                let mp = |s: (i32, i32)| s.0 as f32 * s.1 as f32 / 1e6;
                ui.small(format!("Đang chụp: {}x{} ({:.1} MP)", c.jsize.0, c.jsize.1, mp(c.jsize)));
                let asp = if self.s.ratio == 1 { (16i64, 9i64) } else { (4i64, 3i64) };
                let best = c
                    .jpg_sizes
                    .iter()
                    .filter(|s| (s.0 as i64 * asp.1 - s.1 as i64 * asp.0).abs() <= asp.0.max(asp.1))
                    .max_by_key(|s| s.0 as i64 * s.1 as i64);
                if let Some(b) = best {
                    ui.small(format!("Lớn nhất máy báo cho tỉ lệ này: {}x{} ({:.1} MP)", b.0, b.1, mp(*b)));
                }
            }
            reopen |= ui.checkbox(&mut self.s.raw, "Chụp thêm ảnh RAW (DNG) — chế độ Ảnh").changed();
            if self.s.raw {
                if let Some(c) = &self.cam {
                    ui.small(if c.raw_ok {
                        "RAW: đang bật, mỗi ảnh lưu thêm một tệp .dng cùng tên"
                    } else {
                        "RAW: máy không hỗ trợ hoặc không cho ghép luồng RAW (vẫn chụp JPEG bình thường)"
                    });
                }
            }
            s_changed |= combo(ui, "HDR", &mut self.s.hdr, &["Tắt", "Tự động", "Bật"]);
            s_changed |= combo(ui, "Gộp loạt (giảm nhiễu)", &mut self.s.burst, &["Tắt", "Tự động (cảnh tối)", "Bật"]);
            s_changed |= combo(ui, "Chụp đêm", &mut self.s.night, &["Tắt", "Tự động", "Bật"]);
            s_changed |= combo(ui, "Flash", &mut self.s.flash, &["Tắt", "Tự động", "Bật"]);
            s_changed |= ui.checkbox(&mut self.s.grid, "Hiện lưới").changed();
            reopen |= combo(ui, "Xoay xem trước/ảnh thêm", &mut self.s.prot, &["0°", "90°", "180°", "270°"]);
            s_changed |= combo(ui, "AI khử nhiễu / nhòe (NAFNet)", &mut self.s.ai, &["Tắt", "Khử nhiễu", "Khử nhòe", "Cả hai"]);
            s_changed |= combo(ui, "Độ phân giải xử lý AI", &mut self.s.ai_res, &["Nhanh (≤1024 px)", "Cân bằng (≤1536 px)", "Chất lượng (≤2048 px)"]);
            ui.label("Cần tệp mô hình trong thư mục models cạnh config.txt; chạy sau khi chụp, mất vài chục giây.");
            s_changed |= combo(ui, "Motion blur giả (xem trước)", &mut self.s.mblur, &["Tắt", "Nhẹ", "Vừa", "Mạnh"]);
            s_changed |= ui.checkbox(&mut self.s.perf, "Hiện thông số hiệu năng (fps, ms)").changed();
            ui.separator();
            ui.strong("Video");
            reopen |= combo(ui, "Độ phân giải", &mut self.s.vres, &["1080p", "720p", "4K"]);
            reopen |= combo(ui, "Mã hóa", &mut self.s.vc, &["H.264", "HEVC (H.265)"]);
            reopen |= ui.add(egui::Slider::new(&mut self.s.vbr, 2000..=80000).text("Bitrate kbps")).changed();
            s_changed |= combo(ui, "Chống rung", &mut self.s.eis, &["Tắt", "EIS", "EIS nâng cao", "OIS"]);
            s_changed |= combo(ui, "Thiếu sáng", &mut self.s.vlow, &["Giữ 30 fps", "Cho giảm fps"]);
            s_changed |= ui.checkbox(&mut self.s.audio, "Ghi âm thanh (mic chính của máy)").changed();
            s_changed |= combo(ui, "Kiểu ảnh Live", &mut self.s.lmode, &["1,5 s trước + 1,5 s sau", "3 s trước lúc bấm"]);
            s_changed |= ui.checkbox(&mut self.s.lstab, "Ổn định video ảnh Live (trên máy)").changed();
            s_changed |= ui.checkbox(&mut self.s.vloc, "Ổn định video quay (trên máy)").changed();
            if ui.button("Ổn định ảnh Live đã chụp…").clicked() {
                self.lsw_files = list_live_files();
                self.lsw_open = true;
            }
            ui.label("Dùng thuật toán của plugin CSar Stab; \"Tỉ lệ khung ổn định %\" bên dưới quyết định mức phóng để giấu viền. Mất vài chục giây mỗi ảnh Live, chạy nền.");
            s_changed |= ui.checkbox(&mut self.s.stab, "Ổn định video qua server").changed();
            s_changed |= ui.add(egui::Slider::new(&mut self.s.stabscale, 70..=100).text("Tỉ lệ khung ổn định %")).changed();
            s_changed |= ui.checkbox(&mut self.s.stabext, "Mở rộng viền").changed();
            ui.separator();
            ui.strong("Livestream (RTMP / RTMPS)");
            ui.label("URL máy chủ (rtmp://host/app hoặc rtmps://host:443/app)");
            let r = ui.add(egui::TextEdit::singleline(&mut self.s.sturl).hint_text("rtmps://a.rtmps.youtube.com/live2"));
            if r.gained_focus() {
                self.droid.show_soft_input(true);
            }
            s_changed |= r.changed();
            ui.label("Khoá luồng (stream key)");
            let r = ui.add(egui::TextEdit::singleline(&mut self.s.stkey).password(true));
            if r.gained_focus() {
                self.droid.show_soft_input(true);
            }
            s_changed |= r.changed();
            reopen |= combo(ui, "Codec video", &mut self.s.stc, &["H.264 (AVC)", "H.265 (HEVC)"]);
            if !self.hevc_ok {
                ui.small("Máy này không có bộ mã hóa H.265 → sẽ dùng H.264.");
            }
            ui.horizontal(|ui| {
                ui.label("Bitrate video tối đa (kbps, nhập tay 100–100000):");
                let r = ui.add(egui::TextEdit::singleline(&mut self.br_txt).desired_width(80.0));
                if r.gained_focus() {
                    self.droid.show_soft_input(true);
                }
                if r.lost_focus() {
                    if let Ok(v) = self.br_txt.trim().parse::<i32>() {
                        let v = v.clamp(100, 100_000);
                        if v != self.s.stbr {
                            self.s.stbr = v;
                            s_changed = true;
                            reopen = true;
                        }
                    }
                    self.br_txt = self.s.stbr.to_string();
                }
            });
            ui.small("Bitrate cố định (CBR) và là mức trần: bộ mã hóa được giữ không vượt mức này. Áp dụng từ lần phát sau.");
            reopen |= combo(ui, "Độ phân giải stream", &mut self.s.stres, &["480p", "720p", "1080p"]);
            let mut fi = match self.s.stfps {
                24 => 0,
                60 => 2,
                _ => 1,
            };
            if combo(ui, "FPS", &mut fi, &["24", "30", "60"]) {
                self.s.stfps = [24, 30, 60][fi.clamp(0, 2) as usize];
                reopen = true;
            }
            reopen |= combo(ui, "Khung chủ đạo", &mut self.s.stki, &["1 giây", "2 giây", "4 giây"]);
            reopen |= combo(ui, "Tỉ lệ khung stream", &mut self.s.strat, &SRATIO_NAMES);
            reopen |= ui.checkbox(&mut self.s.stflip, "Xoay 180° (cầm máy ngược)").changed();
            s_changed |= ui.add(egui::Slider::new(&mut self.s.stabr, 32..=256).text("Bitrate âm thanh (kbps)")).changed();
            ui.separator();
            ui.strong("Ổn định video cho livestream (plugin OpenCV)");
            s_changed |= ui.checkbox(&mut self.s.ss_on, "Bật ổn định (cần app plugin đang chạy)").changed();
            s_changed |= ui.add(egui::Slider::new(&mut self.s.ss_str, 0..=100).text("Mức ổn định")).changed();
            s_changed |= ui.add(egui::Slider::new(&mut self.s.ss_crop, 80..=100).text("Tỉ lệ khung giữ lại (%)")).changed();
            s_changed |= ui.add(egui::Slider::new(&mut self.s.ss_smooth, 3..=60).text("Độ làm mượt (khung)")).changed();
            if ui.button("Mở app plugin CSar Stab").clicked() {
                if let Err(e) = media::open_plugin(&self.droid) {
                    self.set_status(&format!("Không mở được plugin (đã cài CSar Stab chưa?): {}", e));
                }
            }
            ui.label("Cổng plugin (localhost)");
            let r = ui.add(egui::TextEdit::singleline(&mut self.s.ss_port).hint_text("7788"));
            if r.gained_focus() {
                self.droid.show_soft_input(true);
            }
            s_changed |= r.changed();
            ui.separator();
            ui.small(format!("Thư mục ảnh/video + config: {}", self.dir.display()));
        });
        self.settings_open = open;

        // cửa sổ nhập lại ảnh Live đã chụp: tách video, ổn định, ghép lại thành Live Photo mới
        let mut lo = self.lsw_open;
        let mut pick_live: Option<PathBuf> = None;
        egui::Window::new("Ổn định ảnh Live đã chụp").open(&mut lo).show(ctx, |ui| {
            ui.label("Chọn ảnh Live trong DCIM/Csan: video bên trong được ổn định rồi ghép lại thành Live Photo mới (tệp gốc giữ nguyên).");
            if ui.button("Làm mới danh sách").clicked() {
                self.lsw_files = list_live_files();
            }
            if self.lsw_files.is_empty() {
                ui.label("Không thấy ảnh Live nào (hoặc Android không cho app đọc thư mục DCIM/Csan).");
            }
            egui::ScrollArea::vertical().max_height(320.0).show(ui, |ui| {
                for p in self.lsw_files.iter() {
                    if ui.button(base_name(p)).clicked() {
                        pick_live = Some(p.clone());
                    }
                }
            });
        });
        self.lsw_open = lo;
        if let Some(p) = pick_live {
            self.lsw_open = false;
            self.spawn_lstab_file(p);
        }

        if s_changed || reopen {
            self.save_cfg();
            if reopen && !busy {
                self.reopen();
            } else {
                self.sync_ctl();
            }
        }
        self.perf_upd_us += t_up.elapsed().as_micros() as u64;
    }
}
