//! Camera2 qua NDK (libcamera2ndk + libmediandk): xem trước YUV + chụp JPEG.
#![allow(non_camel_case_types, non_snake_case, dead_code)]
use std::ffi::{c_char, c_int, c_void, CStr, CString};
use crate::export;
use crate::stream;
use crate::video;
use std::path::PathBuf;
use std::ptr::null_mut;
use std::sync::atomic::{AtomicBool, AtomicI64, AtomicU32, AtomicU64, Ordering};
use std::sync::mpsc::SyncSender;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
use eframe::egui::Color32;

// ---------- kiểu mờ (opaque) ----------
pub enum ACameraManager {}
pub enum ACameraDevice {}
pub enum ACameraMetadata {}
pub enum ACaptureRequest {}
pub enum ACaptureSessionOutputContainer {}
pub enum ACaptureSessionOutput {}
pub enum ACameraOutputTarget {}
pub enum ACameraCaptureSession {}
pub enum AImageReader {}
pub enum AImage {}
pub enum ANativeWindow {}

#[repr(C)]
struct IdList {
    num: c_int,
    ids: *const *const c_char,
}
#[repr(C)]
struct ConstEntry {
    tag: u32,
    typ: u8,
    count: u32,
    data: *const c_void,
}
#[repr(C)]
struct DevCb {
    context: *mut c_void,
    on_disconnected: Option<unsafe extern "C" fn(*mut c_void, *mut ACameraDevice)>,
    on_error: Option<unsafe extern "C" fn(*mut c_void, *mut ACameraDevice, c_int)>,
}
#[repr(C)]
struct SessCb {
    context: *mut c_void,
    on_closed: Option<unsafe extern "C" fn(*mut c_void, *mut ACameraCaptureSession)>,
    on_ready: Option<unsafe extern "C" fn(*mut c_void, *mut ACameraCaptureSession)>,
    on_active: Option<unsafe extern "C" fn(*mut c_void, *mut ACameraCaptureSession)>,
}
#[repr(C)]
struct ImgListener {
    context: *mut c_void,
    on_image_available: Option<unsafe extern "C" fn(*mut c_void, *mut AImageReader)>,
}

#[link(name = "camera2ndk")]
extern "C" {
    fn ACameraManager_create() -> *mut ACameraManager;
    fn ACameraManager_delete(m: *mut ACameraManager);
    fn ACameraManager_getCameraIdList(m: *mut ACameraManager, l: *mut *mut IdList) -> c_int;
    fn ACameraManager_deleteCameraIdList(l: *mut IdList);
    fn ACameraManager_getCameraCharacteristics(m: *mut ACameraManager, id: *const c_char, out: *mut *mut ACameraMetadata) -> c_int;
    fn ACameraMetadata_free(m: *mut ACameraMetadata);
    fn ACameraMetadata_getConstEntry(m: *const ACameraMetadata, tag: u32, e: *mut ConstEntry) -> c_int;
    fn ACameraManager_openCamera(m: *mut ACameraManager, id: *const c_char, cb: *mut DevCb, dev: *mut *mut ACameraDevice) -> c_int;
    fn ACameraDevice_close(d: *mut ACameraDevice) -> c_int;
    fn ACameraDevice_createCaptureRequest(d: *const ACameraDevice, template: c_int, out: *mut *mut ACaptureRequest) -> c_int;
    fn ACaptureRequest_free(r: *mut ACaptureRequest);
    fn ACaptureRequest_addTarget(r: *mut ACaptureRequest, t: *const ACameraOutputTarget) -> c_int;
    fn ACaptureRequest_setEntry_u8(r: *mut ACaptureRequest, tag: u32, count: u32, data: *const u8) -> c_int;
    fn ACaptureRequest_setEntry_i32(r: *mut ACaptureRequest, tag: u32, count: u32, data: *const i32) -> c_int;
    fn ACameraOutputTarget_create(w: *mut ANativeWindow, out: *mut *mut ACameraOutputTarget) -> c_int;
    fn ACameraOutputTarget_free(t: *mut ACameraOutputTarget);
    fn ACaptureSessionOutputContainer_create(out: *mut *mut ACaptureSessionOutputContainer) -> c_int;
    fn ACaptureSessionOutputContainer_add(c: *mut ACaptureSessionOutputContainer, o: *const ACaptureSessionOutput) -> c_int;
    fn ACaptureSessionOutputContainer_remove(c: *mut ACaptureSessionOutputContainer, o: *const ACaptureSessionOutput) -> c_int;
    fn ACaptureSessionOutputContainer_free(c: *mut ACaptureSessionOutputContainer);
    fn ACaptureSessionOutput_create(w: *mut ANativeWindow, out: *mut *mut ACaptureSessionOutput) -> c_int;
    fn ACaptureSessionOutput_free(o: *mut ACaptureSessionOutput);
    fn ACameraDevice_createCaptureSession(
        d: *mut ACameraDevice,
        c: *const ACaptureSessionOutputContainer,
        cb: *const SessCb,
        out: *mut *mut ACameraCaptureSession,
    ) -> c_int;
    fn ACameraCaptureSession_setRepeatingRequest(
        s: *mut ACameraCaptureSession,
        cb: *mut c_void,
        n: c_int,
        reqs: *mut *mut ACaptureRequest,
        seq: *mut c_int,
    ) -> c_int;
    fn ACameraCaptureSession_capture(
        s: *mut ACameraCaptureSession,
        cb: *mut c_void,
        n: c_int,
        reqs: *mut *mut ACaptureRequest,
        seq: *mut c_int,
    ) -> c_int;
    fn ACameraCaptureSession_stopRepeating(s: *mut ACameraCaptureSession) -> c_int;
    fn ACameraCaptureSession_close(s: *mut ACameraCaptureSession);
}

#[link(name = "mediandk")]
extern "C" {
    fn AImageReader_new(w: i32, h: i32, format: i32, max_images: i32, out: *mut *mut AImageReader) -> c_int;
    fn AImageReader_delete(r: *mut AImageReader);
    fn AImageReader_getWindow(r: *mut AImageReader, out: *mut *mut ANativeWindow) -> c_int;
    fn AImageReader_setImageListener(r: *mut AImageReader, l: *mut ImgListener) -> c_int;
    fn AImageReader_acquireLatestImage(r: *mut AImageReader, out: *mut *mut AImage) -> c_int;
    fn AImageReader_acquireNextImage(r: *mut AImageReader, out: *mut *mut AImage) -> c_int;
    fn AImage_delete(i: *mut AImage);
    fn AImage_getTimestamp(i: *const AImage, out: *mut i64) -> c_int;
    fn AImage_getWidth(i: *const AImage, out: *mut i32) -> c_int;
    fn AImage_getHeight(i: *const AImage, out: *mut i32) -> c_int;
    fn AImage_getPlaneData(i: *const AImage, idx: c_int, data: *mut *mut u8, len: *mut c_int) -> c_int;
    fn AImage_getPlaneRowStride(i: *const AImage, idx: c_int, out: *mut c_int) -> c_int;
    fn AImage_getPlanePixelStride(i: *const AImage, idx: c_int, out: *mut c_int) -> c_int;
}

const TEMPLATE_PREVIEW: c_int = 1;
const TEMPLATE_STILL: c_int = 2;
const TEMPLATE_RECORD: c_int = 3;

const T_AE_COMP: u32 = 65537;
const T_AE_LOCK: u32 = 65538;
const T_AE_MODE: u32 = 65539;
const T_AE_REGIONS: u32 = 65540;
const T_AE_FPS: u32 = 65541;
const T_AF_MODE: u32 = 65543;
const T_AF_REGIONS: u32 = 65544;
const T_AF_TRIGGER: u32 = 65545;
const T_AWB_LOCK: u32 = 65546;
const T_VSTAB: u32 = 65553;
const T_AE_COMP_RANGE: u32 = 65557;
const T_AE_COMP_STEP: u32 = 65558;
const T_FLASH_MODE: u32 = 262146;
const T_FLASH_AVAIL: u32 = 327680;
const T_JPEG_ORIENTATION: u32 = 458755;
const T_JPEG_QUALITY: u32 = 458756;
const T_LENS_OIS: u32 = 524292;
const T_LENS_FACING: u32 = 524293;
const T_NR_MODE: u32 = 655360;
const T_CROP: u32 = 851968;
const T_MAX_ZOOM: u32 = 851972;
const T_STREAM_CFG: u32 = 851978;
const T_SENSOR_ORI: u32 = 917517;
const T_ACTIVE_ARRAY: u32 = 983040;
const T_PHYS_SIZE: u32 = 983045;
const T_EXPOSURE_TIME: u32 = 917504;
const T_SENSITIVITY: u32 = 917506;
/// ACAMERA_SENSOR_TIMESTAMP (ns): thời điểm bắt đầu phơi sáng của khung; cùng hệ thời gian với pts khung hình gửi bộ mã hóa
const T_SENSOR_TIMESTAMP: u32 = 917520;
const T_APERTURE: u32 = 524288;
const T_FOCAL: u32 = 524290;
const T_FLASH_STATE: u32 = 262149;

const FMT_YUV: i32 = 0x23;
const FMT_JPEG: i32 = 0x100;
const FMT_PRIVATE: i32 = 0x22;
/// ImageFormat.RAW_SENSOR (RAW16, mẫu 10–14 bit trong ô 16 bit little-endian)
const FMT_RAW: i32 = 0x20;
// Thẻ đặc tính/kết quả dùng cho DNG (số theo NdkCameraMetadataTags.h; sai số thì rơi về giá trị mặc định, xem DngStatic)
const T_SINFO_CFA: u32 = 983042; // SENSOR_INFO_COLOR_FILTER_ARRANGEMENT
const T_SINFO_WHITE: u32 = 983047; // SENSOR_INFO_WHITE_LEVEL
const T_S_REF_ILLUM1: u32 = 917507; // SENSOR_REFERENCE_ILLUMINANT1
const T_S_CAL1: u32 = 917509; // SENSOR_CALIBRATION_TRANSFORM1
const T_S_COLOR1: u32 = 917511; // SENSOR_COLOR_TRANSFORM1
const T_S_FWD1: u32 = 917513; // SENSOR_FORWARD_MATRIX1
const T_S_BLACK: u32 = 917516; // SENSOR_BLACK_LEVEL_PATTERN
const T_S_NEUTRAL: u32 = 917522; // SENSOR_NEUTRAL_COLOR_POINT (kết quả chụp)
// Phát hiện khuôn mặt (chế độ chân dung). STATISTICS = 0x11 → 0x110000; STATISTICS_INFO = 0x12 → 0x120000.
const T_FACE_MODE: u32 = 1114112; // STATISTICS_FACE_DETECT_MODE (yêu cầu)
const T_FACE_LMARKS: u32 = 1114115; // STATISTICS_FACE_LANDMARKS: int32[n*6] mắt trái, mắt phải, miệng (chỉ chế độ FULL)
const T_FACE_RECTS: u32 = 1114116; // STATISTICS_FACE_RECTANGLES: int32[n*4] xmin,ymin,xmax,ymax theo mảng cảm biến
const T_FACE_SCORES: u32 = 1114117; // STATISTICS_FACE_SCORES: byte[n]
const T_SINFO_FACE_MODES: u32 = 1179648; // STATISTICS_INFO_AVAILABLE_FACE_DETECT_MODES: byte[]

// ---------- khuôn mặt (chế độ chân dung) ----------
/// Khuôn mặt thô từ camera, toạ độ theo mảng cảm biến (điểm ảnh).
#[derive(Clone)]
pub struct RawFace {
    pub rect: [i32; 4],
    pub eyes: Option<[i32; 4]>,
    pub mouth: Option<[i32; 2]>,
    pub score: u8,
}

#[derive(Default)]
pub struct FaceSet {
    pub t: Option<Instant>,
    pub faces: Vec<RawFace>,
}

/// Khuôn mặt đã đổi sang toạ độ chuẩn hoá 0..1 của ảnh xem trước đang hiển thị (đã cắt tỉ lệ, xoay, lật).
pub struct DispFace {
    pub rect: [f32; 4],
    pub eyes: Option<[f32; 4]>,
    pub mouth: Option<[f32; 2]>,
}

// ---------- RAW / DNG ----------
/// Khung RAW_SENSOR đã bỏ đệm cuối hàng: w*h mẫu 16 bit little-endian.
pub struct RawFrame {
    pub w: usize,
    pub h: usize,
    pub data: Vec<u8>,
    pub t: Instant,
}

/// Siêu dữ liệu riêng của từng lần chụp RAW (từ kết quả chụp).
#[derive(Clone, Default)]
pub struct RawMeta {
    pub neutral: Vec<f64>,
}

/// Siêu dữ liệu cố định của cảm biến (từ đặc tính camera) để ghi DNG.
#[derive(Clone)]
pub struct DngStatic {
    pub cfa: i32,
    pub white: i32,
    pub black: [i32; 4],
    pub ill1: i32,
    pub color1: Vec<f64>,
    pub cal1: Vec<f64>,
    pub fwd1: Vec<f64>,
}

impl Default for DngStatic {
    fn default() -> DngStatic {
        DngStatic { cfa: 0, white: 1023, black: [64; 4], ill1: 21, color1: Vec::new(), cal1: Vec::new(), fwd1: Vec::new() }
    }
}

// ---------- dữ liệu dùng chung với luồng callback ----------
#[derive(Default)]
pub struct Frame {
    pub w: usize,
    pub h: usize,
    /// Điểm ảnh RGBA đã sẵn dạng Color32 (alpha = 255) để nạp thẳng vào texture, không phải chép lại.
    pub pixels: Vec<Color32>,
}

#[derive(Clone, Default)]
pub struct ShotMeta {
    pub iso: i32,
    pub exp_ns: i64,
    pub aperture: f32,
    pub focal: f32,
    pub ev_steps: i32,
    pub flash_state: u8,
}

#[repr(C)]
struct CaptureCb {
    context: *mut c_void,
    on_started: Option<unsafe extern "C" fn(*mut c_void, *mut ACameraCaptureSession, *const ACaptureRequest, i64)>,
    on_progressed: Option<unsafe extern "C" fn(*mut c_void, *mut ACameraCaptureSession, *mut ACaptureRequest, *const ACameraMetadata)>,
    on_completed: Option<unsafe extern "C" fn(*mut c_void, *mut ACameraCaptureSession, *mut ACaptureRequest, *const ACameraMetadata)>,
    on_failed: Option<unsafe extern "C" fn(*mut c_void, *mut ACameraCaptureSession, *mut ACaptureRequest, *mut c_void)>,
    on_seq_done: Option<unsafe extern "C" fn(*mut c_void, *mut ACameraCaptureSession, c_int, i64)>,
    on_seq_abort: Option<unsafe extern "C" fn(*mut c_void, *mut ACameraCaptureSession, c_int)>,
    on_buf_lost: Option<unsafe extern "C" fn(*mut c_void, *mut ACameraCaptureSession, *mut ACaptureRequest, *mut ANativeWindow, i64)>,
}

unsafe extern "C" fn on_capture_done(ctx: *mut c_void, _s: *mut ACameraCaptureSession, _r: *mut ACaptureRequest, res: *const ACameraMetadata) {
    let sh = &*(ctx as *const Shared);
    let md = res as *mut ACameraMetadata;
    let mut m = ShotMeta::default();
    if let Some(v) = read_i32s(md, T_SENSITIVITY).first() {
        m.iso = *v;
    }
    if let Some(v) = read_i64(md, T_EXPOSURE_TIME) {
        m.exp_ns = v;
    }
    if let Some(v) = read_f32(md, T_APERTURE) {
        m.aperture = v;
    }
    if let Some(v) = read_f32(md, T_FOCAL) {
        m.focal = v;
    }
    if let Some(v) = read_i32s(md, T_AE_COMP).first() {
        m.ev_steps = *v;
    }
    if let Some(v) = read_u8(md, T_FLASH_STATE) {
        m.flash_state = v;
    }
    if let Ok(mut v) = sh.metas.lock() {
        if v.len() < 8 {
            v.push(m);
        }
    }
    // Ảnh RAW: lưu cân bằng trắng lúc chụp (AsShotNeutral) cho tệp DNG
    if sh.raw_armed.fetch_update(Ordering::SeqCst, Ordering::SeqCst, |v| if v > 0 { Some(v - 1) } else { None }).is_ok() {
        let neutral = read_rationals(md, T_S_NEUTRAL);
        if let Ok(mut v) = sh.raw_metas.lock() {
            if v.len() < 4 {
                v.push(RawMeta { neutral });
            }
        }
    }
    // Ảnh Live: gửi mốc thời gian cảm biến của ảnh chính cho luồng Live để cắt clip đối xứng quanh đúng khoảnh khắc chụp
    if sh.live_armed.fetch_update(Ordering::SeqCst, Ordering::SeqCst, |v| if v > 0 { Some(v - 1) } else { None }).is_ok() {
        if let (Some(ts), Ok(g)) = (read_i64(md, T_SENSOR_TIMESTAMP), sh.live_tx.lock()) {
            if let Some(tx) = g.as_ref() {
                let _ = tx.send(ts / 1000);
            }
        }
    }
}

pub struct Shared {
    pub metas: Mutex<Vec<ShotMeta>>,
    pub torch_shot: AtomicBool,
    pub frame: Mutex<Frame>,
    pub seq: AtomicU64,
    pub shots: Mutex<Vec<Vec<u8>>>,
    pub lost: AtomicBool,
    pub closing: AtomicBool,
    /// thống kê cảnh (từ khung xem trước): độ sáng TB 0..255, tỉ lệ tối/sáng theo ‰
    /// đang chờ mốc thời gian cảm biến của ảnh Live vừa bấm chụp
    /// số lần chụp Live đã bấm mà chưa nhận mốc thời gian cảm biến (chụp liên tiếp có thể > 1)
    pub live_armed: AtomicU32,
    /// kiểu ảnh Live: 0 = 1,5 s trước + 1,5 s sau, 1 = 3 s trước lúc bấm (giao diện đặt, luồng Live đọc mỗi lần bấm)
    pub live_mode: Arc<AtomicU32>,
    /// khung RAW đã nhận (tối đa 2) và siêu dữ liệu kết quả chụp tương ứng; số lần chụp RAW chưa nhận kết quả
    pub raws: Mutex<Vec<RawFrame>>,
    pub raw_metas: Mutex<Vec<RawMeta>>,
    pub raw_armed: AtomicU32,
    /// motion blur giả: giao diện bật cờ này thì luồng camera ước lượng chuyển động toàn khung và ghi (mv_x, mv_y) theo điểm
    /// ảnh của ảnh xem trước đã xoay/lật (nội dung dịch bao nhiêu điểm ảnh mỗi khung)
    pub mblur_on: AtomicBool,
    pub mv_x: std::sync::atomic::AtomicI32,
    pub mv_y: std::sync::atomic::AtomicI32,
    pub pmot: Mutex<crate::pmotion::PMotion>,
    /// khuôn mặt mới nhất từ kết quả xem trước; luồng camera chỉ đọc thẻ khi giao diện bật cờ
    pub faces: Mutex<FaceSet>,
    pub faces_on: AtomicBool,
    pub live_tx: Mutex<Option<std::sync::mpsc::Sender<i64>>>,
    /// thời gian chuyển một khung xem trước YUV→RGB (µs, trung bình trượt) — hiện ở bảng hiệu năng
    pub conv_us: AtomicU32,
    pub luma: AtomicU32,
    pub dark_pm: AtomicU32,
    pub bright_pm: AtomicU32,
    rot: i32,
    mirror: bool,
    pw: i32,
    ph: i32,
    /// vùng cắt của khung xem trước (điểm ảnh nguồn, số chẵn): dùng để xem trước đúng khung hình đang phát stream
    pcx: i32,
    pcy: i32,
    pcw: i32,
    pch: i32,
}

unsafe extern "C" fn on_disc(ctx: *mut c_void, _d: *mut ACameraDevice) {
    let sh = &*(ctx as *const Shared);
    sh.lost.store(true, Ordering::SeqCst);
}
unsafe extern "C" fn on_err(ctx: *mut c_void, _d: *mut ACameraDevice, _e: c_int) {
    let sh = &*(ctx as *const Shared);
    sh.lost.store(true, Ordering::SeqCst);
}
unsafe extern "C" fn on_sess(_c: *mut c_void, _s: *mut ACameraCaptureSession) {}

unsafe fn plane(img: *mut AImage, i: c_int) -> Option<(&'static [u8], usize, usize)> {
    let mut p: *mut u8 = null_mut();
    let mut len: c_int = 0;
    let mut rs: c_int = 0;
    let mut ps: c_int = 0;
    if AImage_getPlaneData(img, i, &mut p, &mut len) != 0 || p.is_null() || len <= 0 {
        return None;
    }
    AImage_getPlaneRowStride(img, i, &mut rs);
    AImage_getPlanePixelStride(img, i, &mut ps);
    Some((std::slice::from_raw_parts(p, len as usize), rs.max(0) as usize, ps.max(1) as usize))
}

unsafe extern "C" fn on_preview(ctx: *mut c_void, reader: *mut AImageReader) {
    let sh = &*(ctx as *const Shared);
    if sh.closing.load(Ordering::SeqCst) {
        return;
    }
    let mut img: *mut AImage = null_mut();
    if AImageReader_acquireLatestImage(reader, &mut img) != 0 || img.is_null() {
        return;
    }
    convert(sh, img);
    AImage_delete(img);
}

/// Bản đồ lấy mẫu một mặt phẳng ảnh: chỉ số nguồn = i0 + kx*rx + ky*ry, với rx/ry lấy từ xm/ym.
/// Gộp 3 việc vào một phép tính: cắt (ox,oy,cw,ch), xoay (rot) và co giãn gần nhất (cw,ch → ow,oh).
struct PMap {
    i0: isize,
    kx: isize,
    ky: isize,
    xm: Vec<u32>,
    ym: Vec<u32>,
    lo: isize,
    hi: isize,
}

#[allow(clippy::too_many_arguments)]
fn make_map(rot: i32, cw: usize, ch: usize, ow: usize, oh: usize, ox: usize, oy: usize, rs: usize, ps: usize) -> PMap {
    let (rw, rh) = if rot == 90 || rot == 270 { (ch, cw) } else { (cw, ch) };
    let xm: Vec<u32> = (0..ow).map(|d| (d * rw / ow.max(1)).min(rw.saturating_sub(1)) as u32).collect();
    let ym: Vec<u32> = (0..oh).map(|d| (d * rh / oh.max(1)).min(rh.saturating_sub(1)) as u32).collect();
    let (cwi, chi) = (cw as isize, ch as isize);
    // (hằng, hệ số theo rx, hệ số theo ry) cho toạ độ px, py trong vùng cắt
    let ((p0x, pxx, pxy), (p0y, pyx, pyy)): ((isize, isize, isize), (isize, isize, isize)) = match rot {
        90 => ((0, 0, 1), (chi - 1, -1, 0)),
        270 => ((cwi - 1, 0, -1), (0, 1, 0)),
        180 => ((cwi - 1, -1, 0), (chi - 1, 0, -1)),
        _ => ((0, 1, 0), (0, 0, 1)),
    };
    let (rsi, psi) = (rs as isize, ps as isize);
    let i0 = (oy as isize + p0y) * rsi + (ox as isize + p0x) * psi;
    let kx = pyx * rsi + pxx * psi;
    let ky = pyy * rsi + pxy * psi;
    let (mut lo, mut hi) = (isize::MAX, isize::MIN);
    for rx in [0isize, rw as isize - 1] {
        for ry in [0isize, rh as isize - 1] {
            let v = i0 + kx * rx + ky * ry;
            lo = lo.min(v);
            hi = hi.max(v);
        }
    }
    PMap { i0, kx, ky, xm, ym, lo, hi }
}

fn map_ok(m: &PMap, len: usize) -> bool {
    m.lo >= 0 && (m.hi as usize) < len
}

/// YUV_420_888 -> Color32 (giữ nguyên độ phân giải, cắt theo khung stream nếu có, xoay theo màn hình) + thống kê cảnh.
/// Chia thành vài dải hàng chạy song song để không giữ ImageReader lâu (giữ lâu làm camera giảm tốc,
/// nên lấy nét/phơi sáng/cân bằng trắng tự động bị trễ).
unsafe fn convert(sh: &Shared, img: *mut AImage) {
    let t0 = Instant::now();
    let (y, ys, _) = match plane(img, 0) {
        Some(v) => v,
        None => return,
    };
    let (u, us, ups) = match plane(img, 1) {
        Some(v) => v,
        None => return,
    };
    let (v, vs, vps) = match plane(img, 2) {
        Some(v) => v,
        None => return,
    };
    let (cx, cy, cw, ch) = (sh.pcx.max(0) as usize, sh.pcy.max(0) as usize, sh.pcw.max(0) as usize, sh.pch.max(0) as usize);
    if cw < 2 || ch < 2 {
        return;
    }
    let rot = sh.rot;
    let (dw, dh) = if rot == 90 || rot == 270 { (ch, cw) } else { (cw, ch) };
    let last_y = (cy + ch - 1) * ys + cx + cw - 1;
    let last_u = ((cy + ch - 1) / 2) * us + ((cx + cw - 1) / 2) * ups;
    let last_v = ((cy + ch - 1) / 2) * vs + ((cx + cw - 1) / 2) * vps;
    if last_y >= y.len() || last_u >= u.len() || last_v >= v.len() {
        return;
    }
    let (cwi, chi) = (cw as isize, ch as isize);
    let ((p0x, pxx, pxy), (p0y, pyx, pyy)): ((isize, isize, isize), (isize, isize, isize)) = match rot {
        90 => ((0, 0, 1), (chi - 1, -1, 0)),
        270 => ((cwi - 1, 0, -1), (0, 1, 0)),
        180 => ((cwi - 1, -1, 0), (chi - 1, 0, -1)),
        _ => ((0, 1, 0), (0, 0, 1)),
    };
    let mirror = sh.mirror;
    let (cxi, cyi) = (cx as isize, cy as isize);
    let mut out: Vec<Color32> = vec![Color32::BLACK; dw * dh];
    // Chạy ngay trên luồng của callback: tạo luồng mới mỗi khung làm tăng độ trễ (có thể rơi vào nhân nhỏ) và tranh CPU với giao diện.
    // Duyệt theo ô TILE x TILE: khi xoay 90/270 độ, đọc nguồn theo cột rất tốn cache nếu duyệt từng hàng đích;
    // theo ô thì mỗi dòng cache của nguồn được dùng hết trước khi bị đẩy ra.
    const TILE: usize = 32;
    {
        let y0 = 0usize;
        let chunk: &mut [Color32] = &mut out[..];
        {
                let nrows = chunk.len() / dw;
                let mut by = 0usize;
                while by < nrows {
                    let by_end = (by + TILE).min(nrows);
                    let mut bx = 0usize;
                    while bx < dw {
                        let bx_end = (bx + TILE).min(dw);
                        for ri in by..by_end {
                            let dy = (y0 + ri) as isize;
                            let row = &mut chunk[ri * dw..ri * dw + dw];
                            for dx in bx..bx_end {
                                let mx = (if mirror { dw - 1 - dx } else { dx }) as isize;
                                let px = p0x + pxx * mx + pxy * dy;
                                let py = p0y + pyx * mx + pyy * dy;
                                let ax = (cxi + px) as usize;
                                let ay = (cyi + py) as usize;
                                let yv = *y.get_unchecked(ay * ys + ax) as i32;
                                let iu = (ay >> 1) * us + (ax >> 1) * ups;
                                let iv = (ay >> 1) * vs + (ax >> 1) * vps;
                                let uv = *u.get_unchecked(iu) as i32 - 128;
                                let vv = *v.get_unchecked(iv) as i32 - 128;
                                let r = yv + ((1436 * vv) >> 10);
                                let g = yv - ((352 * uv + 731 * vv) >> 10);
                                let b = yv + ((1814 * uv) >> 10);
                                *row.get_unchecked_mut(dx) = Color32::from_rgb(r.clamp(0, 255) as u8, g.clamp(0, 255) as u8, b.clamp(0, 255) as u8);
                            }
                        }
                        bx = bx_end;
                    }
                    by = by_end;
                }
        }
    }
    // Thống kê cảnh (độ sáng TB, tỉ lệ tối/sáng) không phụ thuộc phép xoay/lật → lấy mẫu thưa 1/16 trực tiếp trên mặt phẳng Y.
    let (mut sum, mut dark, mut bright, mut n) = (0u64, 0u32, 0u32, 0u64);
    let mut sy = cy;
    while sy < cy + ch {
        let rowp = sy * ys;
        let mut sx = cx;
        while sx < cx + cw {
            let yv = *y.get_unchecked(rowp + sx);
            sum += yv as u64;
            if yv < 25 {
                dark += 1;
            } else if yv > 235 {
                bright += 1;
            }
            n += 1;
            sx += 4;
        }
        sy += 4;
    }
    sh.luma.store((sum / n.max(1)) as u32, Ordering::Relaxed);
    sh.dark_pm.store((dark as u64 * 1000 / n.max(1)) as u32, Ordering::Relaxed);
    sh.bright_pm.store((bright as u64 * 1000 / n.max(1)) as u32, Ordering::Relaxed);
    // Motion blur giả: chuyển động toàn khung từ Y ở 1/2 độ phân giải (chỉ chạy khi giao diện bật)
    if sh.mblur_on.load(Ordering::Relaxed) {
        let (hw, hh) = ((cw / 2) / 4 * 4, (ch / 2) / 4 * 4);
        if hw >= 64 && hh >= 64 {
            let mut half = vec![0u8; hw * hh];
            for ty in 0..hh {
                let row = (cy + ty * 2) * ys + cx;
                for tx in 0..hw {
                    half[ty * hw + tx] = *y.get_unchecked(row + tx * 2);
                }
            }
            if let Ok(mut pm) = sh.pmot.lock() {
                let (mx, my) = pm.step(half, hw, hh);
                // 1/2 độ phân giải → điểm ảnh nguồn (×2); nguồn → hiển thị: chuyển vị của ma trận ánh xạ (xoay/lật)
                let (vx, vy) = ((mx * 2) as isize, (my * 2) as isize);
                let sg: isize = if mirror { -1 } else { 1 };
                sh.mv_x.store((pxx * sg * vx + pyx * sg * vy) as i32, Ordering::Relaxed);
                sh.mv_y.store((pxy * vx + pyy * vy) as i32, Ordering::Relaxed);
            }
        }
    } else {
        sh.mv_x.store(0, Ordering::Relaxed);
        sh.mv_y.store(0, Ordering::Relaxed);
    }
    let newf = Frame { w: dw, h: dh, pixels: out };
    let mut _old: Option<Frame> = None;
    if let Ok(mut f) = sh.frame.lock() {
        _old = Some(std::mem::replace(&mut *f, newf));
        sh.seq.fetch_add(1, Ordering::SeqCst);
    }
    let us = t0.elapsed().as_micros().min(u32::MAX as u128) as u32;
    let old = sh.conv_us.load(Ordering::Relaxed);
    sh.conv_us.store(if old == 0 { us } else { (old * 7 + us) / 8 }, Ordering::Relaxed);
}

/// Dữ liệu dùng chung cho luồng livestream (callback của ImageReader stream).
pub struct StreamShared {
    tx: SyncSender<stream::StreamFrame>,
    active: Arc<AtomicBool>,
    rot: i32,
    /// vùng cắt trong khung camera (điểm ảnh, số chẵn) và kích thước ra (ow x oh)
    cx: usize,
    cy: usize,
    cw: usize,
    ch: usize,
    ow: usize,
    oh: usize,
    first_ts: Arc<AtomicI64>,
}

/// Giữ luồng livestream chạy qua lúc đổi camera trước/sau: bộ mã hóa + kết nối RTMP không bị đóng.
pub struct StreamKeep {
    tx: SyncSender<stream::StreamFrame>,
    active: Arc<AtomicBool>,
    first_ts: Arc<AtomicI64>,
    pub streamer: stream::Streamer,
    ow: i32,
    oh: i32,
}

unsafe extern "C" fn on_stream(ctx: *mut c_void, reader: *mut AImageReader) {
    let ss = &*(ctx as *const StreamShared);
    let mut img: *mut AImage = null_mut();
    if AImageReader_acquireLatestImage(reader, &mut img) != 0 || img.is_null() {
        return;
    }
    if ss.active.load(Ordering::Relaxed) {
        convert_stream(ss, img);
    }
    AImage_delete(img);
}

/// YUV_420_888 → NV12 đóng gói chặt: cắt theo tỉ lệ stream, xoay, co giãn gần nhất về ow x oh.
unsafe fn convert_stream(ss: &StreamShared, img: *mut AImage) {
    let (y, ys, _) = match plane(img, 0) {
        Some(v) => v,
        None => return,
    };
    let (u, us, ups) = match plane(img, 1) {
        Some(v) => v,
        None => return,
    };
    let (v, vs, vps) = match plane(img, 2) {
        Some(v) => v,
        None => return,
    };
    let (ow, oh) = (ss.ow, ss.oh);
    if ow < 2 || oh < 2 || ss.cw < 2 || ss.ch < 2 {
        return;
    }
    let my = make_map(ss.rot, ss.cw, ss.ch, ow, oh, ss.cx, ss.cy, ys, 1);
    let mu = make_map(ss.rot, ss.cw / 2, ss.ch / 2, ow / 2, oh / 2, ss.cx / 2, ss.cy / 2, us, ups);
    let mv = make_map(ss.rot, ss.cw / 2, ss.ch / 2, ow / 2, oh / 2, ss.cx / 2, ss.cy / 2, vs, vps);
    if !map_ok(&my, y.len()) || !map_ok(&mu, u.len()) || !map_ok(&mv, v.len()) {
        return;
    }
    let mut out = vec![0u8; ow * oh * 3 / 2];
    let (yo, uvo) = out.split_at_mut(ow * oh);
    for dy in 0..oh {
        let base = my.i0 + my.ky * my.ym[dy] as isize;
        let row = &mut yo[dy * ow..dy * ow + ow];
        for (dx, o) in row.iter_mut().enumerate() {
            *o = *y.get_unchecked((base + my.kx * my.xm[dx] as isize) as usize);
        }
    }
    let (cw2, ch2) = (ow / 2, oh / 2);
    for dy in 0..ch2 {
        let bu = mu.i0 + mu.ky * mu.ym[dy] as isize;
        let bv = mv.i0 + mv.ky * mv.ym[dy] as isize;
        let row = &mut uvo[dy * ow..dy * ow + cw2 * 2];
        for dx in 0..cw2 {
            row[dx * 2] = *u.get_unchecked((bu + mu.kx * mu.xm[dx] as isize) as usize);
            row[dx * 2 + 1] = *v.get_unchecked((bv + mv.kx * mv.xm[dx] as isize) as usize);
        }
    }
    let mut ts: i64 = 0;
    AImage_getTimestamp(img, &mut ts);
    let mut first = ss.first_ts.load(Ordering::Relaxed);
    if first < 0 {
        ss.first_ts.store(ts, Ordering::Relaxed);
        first = ts;
    }
    let _ = ss.tx.try_send(stream::StreamFrame { nv12: out, w: ow as i32, h: oh as i32, ts_us: (ts - first) / 1000 });
}

unsafe extern "C" fn on_jpeg(ctx: *mut c_void, reader: *mut AImageReader) {
    let sh = &*(ctx as *const Shared);
    if sh.closing.load(Ordering::SeqCst) {
        return;
    }
    // Lấy lần lượt mọi ảnh đang chờ: chụp loạt có thể về dồn, acquireLatestImage sẽ bỏ các ảnh cũ.
    loop {
        let mut img: *mut AImage = null_mut();
        if AImageReader_acquireNextImage(reader, &mut img) != 0 || img.is_null() {
            break;
        }
        if let Some((data, _, _)) = plane(img, 0) {
            if let Ok(mut v) = sh.shots.lock() {
                v.push(data.to_vec());
            }
        }
        AImage_delete(img);
    }
}

unsafe fn read_bytes(md: *mut ACameraMetadata, tag: u32) -> Vec<u8> {
    let mut e = ConstEntry { tag: 0, typ: 0, count: 0, data: std::ptr::null() };
    if ACameraMetadata_getConstEntry(md, tag, &mut e) != 0 || e.data.is_null() {
        return Vec::new();
    }
    std::slice::from_raw_parts(e.data as *const u8, e.count as usize).to_vec()
}

/// Kết quả của từng khung xem trước (chỉ gắn khi chế độ chân dung bật): lấy khuôn mặt, mắt, miệng do camera phát hiện.
unsafe extern "C" fn on_preview_done(ctx: *mut c_void, _s: *mut ACameraCaptureSession, _r: *mut ACaptureRequest, res: *const ACameraMetadata) {
    let sh = &*(ctx as *const Shared);
    if !sh.faces_on.load(Ordering::Relaxed) {
        return;
    }
    let md = res as *mut ACameraMetadata;
    let rects = read_i32s(md, T_FACE_RECTS);
    let n = rects.len() / 4;
    let scores = read_bytes(md, T_FACE_SCORES);
    let lm = read_i32s(md, T_FACE_LMARKS);
    let mut faces: Vec<RawFace> = Vec::new();
    for i in 0..n.min(4) {
        let score = scores.get(i).copied().unwrap_or(100);
        if score < 40 {
            continue;
        }
        let r = [rects[i * 4], rects[i * 4 + 1], rects[i * 4 + 2], rects[i * 4 + 3]];
        if r[2] <= r[0] || r[3] <= r[1] {
            continue;
        }
        let (mut eyes, mut mouth) = (None, None);
        if lm.len() >= (i + 1) * 6 {
            let l = &lm[i * 6..i * 6 + 6];
            if l.iter().all(|v| *v >= 0) {
                eyes = Some([l[0], l[1], l[2], l[3]]);
                mouth = Some([l[4], l[5]]);
            }
        }
        faces.push(RawFace { rect: r, eyes, mouth, score });
    }
    if let Ok(mut g) = sh.faces.lock() {
        g.t = Some(Instant::now());
        g.faces = faces;
    }
}

unsafe extern "C" fn on_raw(ctx: *mut c_void, reader: *mut AImageReader) {
    let sh = &*(ctx as *const Shared);
    if sh.closing.load(Ordering::SeqCst) {
        return;
    }
    loop {
        let mut img: *mut AImage = null_mut();
        if AImageReader_acquireNextImage(reader, &mut img) != 0 || img.is_null() {
            break;
        }
        let (mut w, mut h) = (0i32, 0i32);
        AImage_getWidth(img, &mut w);
        AImage_getHeight(img, &mut h);
        if let Some((data, rs, ps)) = plane(img, 0) {
            let (wu, hu) = (w.max(0) as usize, h.max(0) as usize);
            if ps == 2 && wu > 0 && hu > 0 && rs >= wu * 2 && data.len() >= rs * (hu - 1) + wu * 2 {
                let mut out: Vec<u8> = Vec::with_capacity(wu * hu * 2);
                for y in 0..hu {
                    out.extend_from_slice(&data[y * rs..y * rs + wu * 2]);
                }
                if let Ok(mut v) = sh.raws.lock() {
                    if v.len() >= 2 {
                        v.remove(0);
                    }
                    v.push(RawFrame { w: wu, h: hu, data: out, t: Instant::now() });
                }
            }
        }
        AImage_delete(img);
    }
}

// ---------- thông tin / điều khiển ----------
#[derive(Clone, Default)]
pub struct Info {
    pub act: [i32; 4], // left, top, width, height
    pub max_zoom: f32,
    pub has_flash: bool,
    pub ev_min: i32,
    pub ev_max: i32,
    pub ev_step: f32,
    pub phys: [f32; 2],
    pub sensor_ori: i32,
}

#[derive(Clone)]
pub struct Ctl {
    pub zoom: f32,
    pub torch: bool,
    pub ae_lock: bool,
    pub awb_lock: bool,
    pub af: Option<(f32, f32)>,
    pub night: bool,
    pub eis: u8,
    pub low_fps: bool,
    pub recording: bool,
    /// bật phát hiện khuôn mặt trong yêu cầu xem trước
    pub faces: bool,
}

impl Default for Ctl {
    fn default() -> Ctl {
        Ctl { zoom: 1.0, torch: false, ae_lock: false, awb_lock: false, af: None, night: false, eis: 0, low_fps: false, recording: false, faces: false }
    }
}

pub struct OpenOpts {
    pub front: bool,
    pub dir: PathBuf,
    pub video: bool,
    pub wide: bool,
    pub vres: u8, // 0=1080p 1=720p 2=4K
    pub vhevc: bool,
    pub vbr_kbps: i32,
    pub vfps: i32,
    pub jpeg_q: u8,
    pub live: bool,
    pub live_hevc: bool,
    pub compat: bool,
    pub rot_extra: i32,
    pub live_audio: bool,
    pub pres: u8,
    /// chụp thêm khung RAW (DNG) cùng với JPEG; chỉ chế độ Ảnh
    pub raw: bool,
    pub stream: Option<StreamOpts>,
}

pub struct StreamOpts {
    pub res: i32,
    /// tỉ lệ khung hình ra (rộng, cao): (16,9) ngang, (9,16) dọc, (4,3), (1,1)...
    pub ratio: (i32, i32),
    /// xoay thêm 180° (cầm máy ngược)
    pub flip: bool,
    pub fps: i32,
    pub vbr_kbps: i32,
    pub hevc: bool,
    pub iframe_s: i32,
}

unsafe fn read_i32s(md: *mut ACameraMetadata, tag: u32) -> Vec<i32> {
    let mut e = ConstEntry { tag: 0, typ: 0, count: 0, data: std::ptr::null() };
    if ACameraMetadata_getConstEntry(md, tag, &mut e) != 0 || e.data.is_null() {
        return Vec::new();
    }
    std::slice::from_raw_parts(e.data as *const i32, e.count as usize).to_vec()
}
unsafe fn read_u8(md: *mut ACameraMetadata, tag: u32) -> Option<u8> {
    let mut e = ConstEntry { tag: 0, typ: 0, count: 0, data: std::ptr::null() };
    if ACameraMetadata_getConstEntry(md, tag, &mut e) != 0 || e.data.is_null() || e.count == 0 {
        return None;
    }
    Some(*(e.data as *const u8))
}
unsafe fn read_i64(md: *mut ACameraMetadata, tag: u32) -> Option<i64> {
    let mut e = ConstEntry { tag: 0, typ: 0, count: 0, data: std::ptr::null() };
    if ACameraMetadata_getConstEntry(md, tag, &mut e) != 0 || e.data.is_null() || e.count == 0 {
        return None;
    }
    Some(*(e.data as *const i64))
}
unsafe fn read_f32s(md: *mut ACameraMetadata, tag: u32) -> Vec<f32> {
    let mut e = ConstEntry { tag: 0, typ: 0, count: 0, data: std::ptr::null() };
    if ACameraMetadata_getConstEntry(md, tag, &mut e) != 0 || e.data.is_null() {
        return Vec::new();
    }
    std::slice::from_raw_parts(e.data as *const f32, e.count as usize).to_vec()
}
unsafe fn read_f32(md: *mut ACameraMetadata, tag: u32) -> Option<f32> {
    let mut e = ConstEntry { tag: 0, typ: 0, count: 0, data: std::ptr::null() };
    if ACameraMetadata_getConstEntry(md, tag, &mut e) != 0 || e.data.is_null() || e.count == 0 {
        return None;
    }
    Some(*(e.data as *const f32))
}

/// Thẻ kiểu RATIONAL (ACAMERA_TYPE_RATIONAL = 5): các cặp (tử, mẫu) int32 → số thực.
unsafe fn read_rationals(md: *mut ACameraMetadata, tag: u32) -> Vec<f64> {
    let mut e = ConstEntry { tag: 0, typ: 0, count: 0, data: std::ptr::null() };
    if ACameraMetadata_getConstEntry(md, tag, &mut e) != 0 || e.data.is_null() || e.typ != 5 {
        return Vec::new();
    }
    let p = e.data as *const i32;
    (0..e.count as usize)
        .map(|i| {
            let n = *p.add(2 * i);
            let d = *p.add(2 * i + 1);
            if d == 0 {
                0.0
            } else {
                n as f64 / d as f64
            }
        })
        .collect()
}

fn pick_aspect(list: &[(i32, i32)], r: (i32, i32), max_area: i64) -> Option<(i32, i32)> {
    let ok = |s: &&(i32, i32)| (s.0 as i64 * r.1 as i64 - s.1 as i64 * r.0 as i64).abs() <= (r.0.max(r.1) as i64) && s.0 as i64 * s.1 as i64 <= max_area;
    list.iter().filter(ok).max_by_key(|s| s.0 as i64 * s.1 as i64).cloned()
}

/// Khung có tỉ lệ gần nhất với `r` (dùng khi máy không có khung đúng tỉ lệ).
fn closest_aspect(list: &[(i32, i32)], r: (i32, i32), max_area: i64) -> Option<(i32, i32)> {
    let target = r.0 as f64 / r.1 as f64;
    list.iter()
        .filter(|s| s.0 as i64 * s.1 as i64 <= max_area)
        .min_by(|a, b| {
            let da = (a.0 as f64 / a.1 as f64 - target).abs();
            let db = (b.0 as f64 / b.1 as f64 - target).abs();
            da.partial_cmp(&db).unwrap_or(std::cmp::Ordering::Equal)
        })
        .cloned()
}

fn largest_under(list: &[(i32, i32)], max_area: i64) -> Option<(i32, i32)> {
    list.iter().filter(|s| s.0 as i64 * s.1 as i64 <= max_area).max_by_key(|s| s.0 as i64 * s.1 as i64).cloned()
}

/// Kích thước khung stream (rộng, cao) theo tỉ lệ và cạnh ngắn (480/720/1080).
fn stream_dims(so: &StreamOpts) -> (i32, i32) {
    let th = [480i64, 720, 1080][so.res.clamp(0, 2) as usize];
    let (a, b) = (so.ratio.0.max(1) as i64, so.ratio.1.max(1) as i64);
    let long = ((th * a.max(b) / a.min(b)) as i32) & !1;
    if a >= b {
        (long, th as i32)
    } else {
        (th as i32, long)
    }
}

/// Kế hoạch lấy khung cho stream: chọn khung YUV của camera, vùng cắt giữa và kích thước ra.
struct SPlan {
    sw: i32,
    sh: i32,
    cx: i32,
    cy: i32,
    cw: i32,
    ch: i32,
    ow: i32,
    oh: i32,
    rot: i32,
}

fn plan_stream(yuv: &[(i32, i32)], ow: i32, oh: i32, rot: i32) -> SPlan {
    let (lw, lh) = if rot == 90 || rot == 270 { (oh, ow) } else { (ow, oh) };
    let crop_of = |w: i32, h: i32| -> (i32, i32) {
        if (w as i64) * (lh as i64) >= (h as i64) * (lw as i64) {
            ((((h as i64) * (lw as i64) / (lh as i64)) as i32) & !1, h & !1)
        } else {
            (w & !1, (((w as i64) * (lh as i64) / (lw as i64)) as i32) & !1)
        }
    };
    let mut best: Option<((i64, i64, i64), (i32, i32))> = None;
    for &(w, h) in yuv {
        if w < 2 || h < 2 {
            continue;
        }
        let (cw, ch) = crop_of(w, h);
        if cw < 2 || ch < 2 {
            continue;
        }
        let area = cw as i64 * ch as i64;
        // đủ độ phân giải (không phải phóng to) ưu tiên trước, rồi vùng cắt nhỏ nhất, rồi khung nguồn nhỏ nhất
        let key = if cw >= lw && ch >= lh { (0i64, area, w as i64 * h as i64) } else { (1i64, -area, w as i64 * h as i64) };
        if best.as_ref().map(|b| key < b.0).unwrap_or(true) {
            best = Some((key, (w, h)));
        }
    }
    let (w, h) = best.map(|b| b.1).unwrap_or((1280, 720));
    let (cw, ch) = crop_of(w, h);
    SPlan { sw: w, sh: h, cx: ((w - cw) / 2) & !1, cy: ((h - ch) / 2) & !1, cw, ch, ow, oh, rot }
}

fn rtime() -> u128 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_millis()).unwrap_or(0)
}

// ---------- Camera ----------
pub struct Camera {
    pub sh: Arc<Shared>,
    pub info: Info,
    pub ctl: Ctl,
    /// vùng khung xem trước nằm trong khung camera (chuẩn hoá 0..1: x, y, rộng, cao), dùng đổi toạ độ chạm lấy nét
    pub pcrop: [f32; 4],
    pub video: bool,
    pub vsize: (i32, i32),
    pub jsize: (i32, i32),
    /// mọi kích thước JPEG máy báo (để hiện trong Cài đặt)
    pub jpg_sizes: Vec<(i32, i32)>,
    /// đã thêm được luồng RAW vào phiên camera (máy hỗ trợ và cho ghép cùng xem trước + JPEG)
    pub raw_ok: bool,
    /// chế độ phát hiện khuôn mặt dùng được: 0 = không hỗ trợ, 1 = ô khuôn mặt, 2 = thêm mắt/miệng
    pub face_mode: u8,
    pub dng: DngStatic,
    raw_size: (i32, i32),
    rd_r: *mut AImageReader,
    out_r: *mut ACaptureSessionOutput,
    tgt_r: *mut ACameraOutputTarget,
    lis_r: Box<ImgListener>,
    pub rec: Option<video::Recorder>,
    enc: Option<video::Encoder>,
    live: Option<video::Live>,
    jpeg_q: u8,
    vfps: i32,
    dir: PathBuf,
    ctx: *const Shared,
    mgr: *mut ACameraManager,
    dev: *mut ACameraDevice,
    rd_p: *mut AImageReader,
    rd_j: *mut AImageReader,
    cont: *mut ACaptureSessionOutputContainer,
    out_p: *mut ACaptureSessionOutput,
    out_j: *mut ACaptureSessionOutput,
    out_v: *mut ACaptureSessionOutput,
    tgt_p: *mut ACameraOutputTarget,
    tgt_j: *mut ACameraOutputTarget,
    tgt_v: *mut ACameraOutputTarget,
    sess: *mut ACameraCaptureSession,
    req_p: *mut ACaptureRequest,
    dev_cb: Box<DevCb>,
    sess_cb: Box<SessCb>,
    lis_p: Box<ImgListener>,
    lis_j: Box<ImgListener>,
    rd_s: *mut AImageReader,
    out_s: *mut ACaptureSessionOutput,
    tgt_s: *mut ACameraOutputTarget,
    lis_s: Box<ImgListener>,
    ss: *const StreamShared,
    benc: Option<stream::BufEncoder>,
    srx: Option<std::sync::mpsc::Receiver<stream::StreamFrame>>,
    streamer: Option<stream::Streamer>,
    sactive: Arc<AtomicBool>,
    /// hết hạn này thì bỏ vùng AF/AE đã chạm + huỷ khoá lấy nét để AF liên tục chạy lại
    af_until: Option<Instant>,
}

// Camera chỉ được dựng xong trên luồng nền rồi chuyển một lần sang luồng giao diện; các đối tượng NDK (thiết bị, phiên, đọc ảnh)
// là tay cầm an toàn giữa các luồng, các callback chỉ trỏ tới Arc<Shared> và các hộp cấp phát (địa chỉ ổn định).
unsafe impl Send for Camera {}

impl Camera {
    pub fn open(o: OpenOpts) -> Result<Camera, String> {
        let mut none: Option<StreamKeep> = None;
        Camera::open_keep(o, &mut none)
    }

    /// Mở camera; nếu `keep` có luồng livestream đang chạy thì nối camera mới vào đúng luồng đó
    /// (bộ mã hóa và kết nối RTMP giữ nguyên). Mở lỗi thì `keep` vẫn còn nguyên để thử lại.
    pub fn open_keep(o: OpenOpts, keep: &mut Option<StreamKeep>) -> Result<Camera, String> {
        unsafe {
            let mgr = ACameraManager_create();
            if mgr.is_null() {
                return Err("Không tạo được ACameraManager".into());
            }
            let mut list: *mut IdList = null_mut();
            if ACameraManager_getCameraIdList(mgr, &mut list) != 0 || list.is_null() {
                ACameraManager_delete(mgr);
                return Err("Không lấy được danh sách camera".into());
            }
            let n = (*list).num.max(0) as usize;
            let mut chosen: Option<CString> = None;
            let mut first: Option<CString> = None;
            for i in 0..n {
                let id = *(*list).ids.add(i);
                if first.is_none() {
                    first = Some(CStr::from_ptr(id).to_owned());
                }
                let mut md: *mut ACameraMetadata = null_mut();
                if ACameraManager_getCameraCharacteristics(mgr, id, &mut md) == 0 && !md.is_null() {
                    if let Some(f) = read_u8(md, T_LENS_FACING) {
                        if chosen.is_none() && ((o.front && f == 0) || (!o.front && f == 1)) {
                            chosen = Some(CStr::from_ptr(id).to_owned());
                        }
                    }
                    ACameraMetadata_free(md);
                }
            }
            ACameraManager_deleteCameraIdList(list);
            let id = match chosen.or(first) {
                Some(i) => i,
                None => {
                    ACameraManager_delete(mgr);
                    return Err("Máy không có camera".into());
                }
            };

            // đặc tính camera
            let mut info = Info { act: [0, 0, 4000, 3000], max_zoom: 1.0, has_flash: false, ev_min: 0, ev_max: 0, ev_step: 0.0, phys: [0.0, 0.0], sensor_ori: if o.front { 270 } else { 90 } };
            let mut yuv: Vec<(i32, i32)> = Vec::new();
            let mut jpg: Vec<(i32, i32)> = Vec::new();
            let mut prv: Vec<(i32, i32)> = Vec::new();
            let mut rawv: Vec<(i32, i32)> = Vec::new();
            let mut dng = DngStatic::default();
            let mut face_mode = 0u8;
            let mut md: *mut ACameraMetadata = null_mut();
            if ACameraManager_getCameraCharacteristics(mgr, id.as_ptr(), &mut md) == 0 && !md.is_null() {
                let a = read_i32s(md, T_ACTIVE_ARRAY);
                if a.len() >= 4 {
                    info.act = [a[0], a[1], a[2], a[3]];
                }
                info.max_zoom = read_f32(md, T_MAX_ZOOM).unwrap_or(1.0).max(1.0);
                let ph = read_f32s(md, T_PHYS_SIZE);
                if ph.len() >= 2 {
                    info.phys = [ph[0], ph[1]];
                }
                info.has_flash = read_u8(md, T_FLASH_AVAIL).unwrap_or(0) == 1;
                let r = read_i32s(md, T_AE_COMP_RANGE);
                if r.len() >= 2 {
                    info.ev_min = r[0];
                    info.ev_max = r[1];
                }
                let st = read_i32s(md, T_AE_COMP_STEP);
                if st.len() >= 2 && st[1] != 0 {
                    info.ev_step = st[0] as f32 / st[1] as f32;
                }
                let cfg = read_i32s(md, T_STREAM_CFG);
                for c in cfg.chunks(4) {
                    if c.len() < 4 || c[3] != 0 {
                        continue;
                    }
                    match c[0] {
                        FMT_JPEG => jpg.push((c[1], c[2])),
                        FMT_YUV => yuv.push((c[1], c[2])),
                        FMT_PRIVATE => prv.push((c[1], c[2])),
                        FMT_RAW => rawv.push((c[1], c[2])),
                        _ => {}
                    }
                }
                // siêu dữ liệu cho DNG; giá trị ngoài khoảng hợp lý thì giữ mặc định
                dng.cfa = (read_u8(md, T_SINFO_CFA).unwrap_or(0) as i32).clamp(0, 3);
                if let Some(w) = read_i32s(md, T_SINFO_WHITE).first().copied() {
                    if (255..=65535).contains(&w) {
                        dng.white = w;
                    }
                }
                let bl = read_i32s(md, T_S_BLACK);
                if bl.len() >= 4 && bl.iter().take(4).all(|v| *v >= 0 && *v < dng.white) {
                    dng.black = [bl[0], bl[1], bl[2], bl[3]];
                }
                if let Some(v) = read_u8(md, T_S_REF_ILLUM1) {
                    dng.ill1 = v as i32;
                }
                dng.color1 = read_rationals(md, T_S_COLOR1);
                dng.cal1 = read_rationals(md, T_S_CAL1);
                dng.fwd1 = read_rationals(md, T_S_FWD1);
                let fm = read_bytes(md, T_SINFO_FACE_MODES);
                face_mode = if fm.contains(&2) {
                    2
                } else if fm.contains(&1) {
                    1
                } else {
                    0
                };
                ACameraMetadata_free(md);
            }
            let raw_size = rawv.iter().copied().max_by_key(|s| s.0 as i64 * s.1 as i64).unwrap_or((0, 0));
            // hướng ảnh: cảm biến điện thoại dọc thường xoay 90° (sau) / 270° (trước); có thể chỉnh thêm trong Cài đặt
            info.sensor_ori = (info.sensor_ori + o.rot_extra).rem_euclid(360);

            // chọn kích thước
            let aspect = if o.wide { (16, 9) } else { (4, 3) };
            // độ phân giải ảnh: 0 = tối đa, 1 = 8 MP, 2 = 4 MP, 3 = 2 MP
            // Mức tối đa trước đây chặn ở 12,6 MP nên cảm biến 13 MP (4160x3120 = 13,0 MP) bị loại và rơi xuống ~7–8 MP;
            // nay là 20 MP (vẫn loại các chế độ 48/50/108 MP của cảm biến lớn: chậm, tốn RAM, hay không ổn định).
            let cap = [20_000_000i64, 8_400_000, 4_300_000, 2_200_000][(o.pres as usize).min(3)];
            let (jmax, pmax): (i64, i64) = if o.compat { (cap.min(3_300_000), 400_000) } else { (cap, 1_400_000) };
            let jsize = pick_aspect(&jpg, aspect, jmax).or_else(|| largest_under(&jpg, jmax)).unwrap_or(if o.compat { (1280, 720) } else { (1920, 1080) });
            let target_h = match o.vres {
                1 => 720,
                2 => 2160,
                _ => 1080,
            };
            let vsize = {
                let pick = |a: (i64, i64)| -> Option<(i32, i32)> {
                    prv.iter()
                        .cloned()
                        .filter(|s| s.1 <= target_h && (s.0 as i64 * a.1 - s.1 as i64 * a.0).abs() <= a.0.max(a.1))
                        .max_by_key(|s| s.0 as i64 * s.1 as i64)
                };
                pick((aspect.0 as i64, aspect.1 as i64)).or_else(|| pick((16, 9))).unwrap_or(if o.wide { (1920, 1080) } else { (1440, 1080) })
            };
            // livestream: tỉ lệ ra → khung camera + vùng cắt + kích thước ra
            let splan: Option<SPlan> = if let Some(so) = &o.stream {
                let (ow, oh) = match keep.as_ref() {
                    Some(k) => (k.ow, k.oh),
                    None => stream_dims(so),
                };
                let mut rot = if oh > ow { info.sensor_ori } else { 0 };
                if so.flip {
                    rot = (rot + 180) % 360;
                }
                Some(plan_stream(&yuv, ow, oh, rot))
            } else {
                None
            };
            let ssize: (i32, i32) = splan.as_ref().map(|p| (p.sw, p.sh)).unwrap_or((0, 0));
            let refsz = if o.stream.is_some() { ssize } else if o.video { vsize } else { jsize };
            let psize = pick_aspect(&yuv, refsz, pmax).or_else(|| largest_under(&yuv, pmax)).unwrap_or((640, 480));
            // vùng cắt của khung xem trước = cùng khung hình với stream (theo tỉ lệ so với khung nguồn)
            let (pcrop_n, pc): ([f32; 4], [i32; 4]) = match &splan {
                Some(sp) if sp.sw > 0 && sp.sh > 0 => {
                    let fx = sp.cx as f64 / sp.sw as f64;
                    let fy = sp.cy as f64 / sp.sh as f64;
                    let fw = sp.cw as f64 / sp.sw as f64;
                    let fh = sp.ch as f64 / sp.sh as f64;
                    let pcw = (((fw * psize.0 as f64).round() as i32) & !1).clamp(2, psize.0 & !1);
                    let pch = (((fh * psize.1 as f64).round() as i32) & !1).clamp(2, psize.1 & !1);
                    let pcx = (((fx * psize.0 as f64).round() as i32) & !1).clamp(0, (psize.0 - pcw).max(0) & !1);
                    let pcy = (((fy * psize.1 as f64).round() as i32) & !1).clamp(0, (psize.1 - pch).max(0) & !1);
                    ([fx as f32, fy as f32, fw as f32, fh as f32], [pcx, pcy, pcw, pch])
                }
                _ => ([0.0, 0.0, 1.0, 1.0], [0, 0, psize.0 & !1, psize.1 & !1]),
            };

            let sh = Arc::new(Shared {
                frame: Mutex::new(Frame::default()),
                seq: AtomicU64::new(0),
                shots: Mutex::new(Vec::new()),
                lost: AtomicBool::new(false),
                closing: AtomicBool::new(false),
                metas: Mutex::new(Vec::new()),
                torch_shot: AtomicBool::new(false),
                conv_us: AtomicU32::new(0),
                live_armed: AtomicU32::new(0),
                live_mode: Arc::new(AtomicU32::new(0)),
                raws: Mutex::new(Vec::new()),
                raw_metas: Mutex::new(Vec::new()),
                raw_armed: AtomicU32::new(0),
                mblur_on: AtomicBool::new(false),
                mv_x: std::sync::atomic::AtomicI32::new(0),
                mv_y: std::sync::atomic::AtomicI32::new(0),
                pmot: Mutex::new(crate::pmotion::PMotion::new()),
                faces: Mutex::new(FaceSet::default()),
                faces_on: AtomicBool::new(false),
                live_tx: Mutex::new(None),
                luma: AtomicU32::new(128),
                dark_pm: AtomicU32::new(0),
                bright_pm: AtomicU32::new(0),
                rot: info.sensor_ori,
                mirror: o.front,
                pw: psize.0,
                ph: psize.1,
                pcx: pc[0],
                pcy: pc[1],
                pcw: pc[2],
                pch: pc[3],
            });
            let ctx = Arc::into_raw(sh.clone());
            let ctxp = ctx as *mut c_void;
            let mut c = Camera {
                sh,
                info,
                ctl: Ctl::default(),
                pcrop: pcrop_n,
                video: o.video || o.stream.is_some(),
                vsize,
                jsize,
                jpg_sizes: jpg.clone(),
                raw_ok: false,
                face_mode,
                dng,
                raw_size,
                rd_r: null_mut(),
                out_r: null_mut(),
                tgt_r: null_mut(),
                lis_r: Box::new(ImgListener { context: ctxp, on_image_available: Some(on_raw) }),
                rec: None,
                enc: None,
                live: None,
                jpeg_q: o.jpeg_q,
                vfps: o.stream.as_ref().map(|s| s.fps).unwrap_or(o.vfps),
                dir: o.dir.clone(),
                ctx,
                mgr,
                dev: null_mut(),
                rd_p: null_mut(),
                rd_j: null_mut(),
                cont: null_mut(),
                out_p: null_mut(),
                out_j: null_mut(),
                out_v: null_mut(),
                tgt_p: null_mut(),
                tgt_j: null_mut(),
                tgt_v: null_mut(),
                sess: null_mut(),
                req_p: null_mut(),
                dev_cb: Box::new(DevCb { context: ctxp, on_disconnected: Some(on_disc), on_error: Some(on_err) }),
                sess_cb: Box::new(SessCb { context: ctxp, on_closed: Some(on_sess), on_ready: Some(on_sess), on_active: Some(on_sess) }),
                lis_p: Box::new(ImgListener { context: ctxp, on_image_available: Some(on_preview) }),
                lis_j: Box::new(ImgListener { context: ctxp, on_image_available: Some(on_jpeg) }),
                rd_s: null_mut(),
                out_s: null_mut(),
                tgt_s: null_mut(),
                lis_s: Box::new(ImgListener { context: null_mut(), on_image_available: None }),
                ss: std::ptr::null(),
                benc: None,
                srx: None,
                streamer: None,
                sactive: Arc::new(AtomicBool::new(false)),
                af_until: None,
            };

            if AImageReader_new(psize.0, psize.1, FMT_YUV, 4, &mut c.rd_p) != 0 || c.rd_p.is_null() {
                return Err(format!("Không tạo được reader xem trước {}x{}", psize.0, psize.1));
            }
            AImageReader_setImageListener(c.rd_p, &mut *c.lis_p);
            let mut win_p: *mut ANativeWindow = null_mut();
            AImageReader_getWindow(c.rd_p, &mut win_p);
            if win_p.is_null() {
                return Err("Không lấy được surface xem trước".into());
            }
            let mut win_x: *mut ANativeWindow = null_mut();
            let mut win_l: *mut ANativeWindow = null_mut();
            let mut win_st: *mut ANativeWindow = null_mut();
            let mut win_r: *mut ANativeWindow = null_mut();
            if o.video {
                let bitrate = o.vbr_kbps.max(1000) * 1000;
                let enc = match video::Encoder::new(vsize.0, vsize.1, o.vfps, bitrate, o.vhevc) {
                    Ok(e) => e,
                    Err(e1) => {
                        if o.vhevc {
                            video::Encoder::new(vsize.0, vsize.1, o.vfps, bitrate, false).map_err(|e2| format!("{} / {}", e1, e2))?
                        } else {
                            return Err(e1);
                        }
                    }
                };
                win_x = enc.window;
                c.enc = Some(enc);
            } else if o.stream.is_none() {
                if AImageReader_new(jsize.0, jsize.1, FMT_JPEG, 4, &mut c.rd_j) != 0 || c.rd_j.is_null() {
                    return Err(format!("Không tạo được reader JPEG {}x{}", jsize.0, jsize.1));
                }
                AImageReader_setImageListener(c.rd_j, &mut *c.lis_j);
                AImageReader_getWindow(c.rd_j, &mut win_x);
                if win_x.is_null() {
                    return Err("Không lấy được surface JPEG".into());
                }
                if o.raw && !o.live && !o.compat && c.raw_size.0 > 0 && c.raw_size.1 > 0 {
                    if AImageReader_new(c.raw_size.0, c.raw_size.1, FMT_RAW, 2, &mut c.rd_r) == 0 && !c.rd_r.is_null() {
                        AImageReader_setImageListener(c.rd_r, &mut *c.lis_r);
                        AImageReader_getWindow(c.rd_r, &mut win_r);
                    }
                }
                if o.live {
                    let lsz = pick_aspect(&prv, jsize, 2_400_000)
                        .or_else(|| pick_aspect(&prv, jsize, 4_500_000))
                        .or_else(|| closest_aspect(&prv, jsize, 2_400_000))
                        .unwrap_or((1280, 720));
                    let enc = match video::Encoder::new_with(lsz.0, lsz.1, 30, 10_000_000, o.live_hevc, 0.25) {
                        Ok(e) => e,
                        Err(e1) => {
                            if o.live_hevc {
                                video::Encoder::new_with(lsz.0, lsz.1, 30, 10_000_000, false, 0.25).map_err(|e2| format!("Live: {} / {}", e1, e2))?
                            } else {
                                return Err(format!("Live: {}", e1));
                            }
                        }
                    };
                    win_l = enc.window;
                    c.enc = Some(enc);
                }
            }

            if let (Some(so), Some(sp)) = (&o.stream, &splan) {
                let (tx, rx_new, active, first_ts) = match keep.as_ref() {
                    Some(k) => (k.tx.clone(), None, k.active.clone(), k.first_ts.clone()),
                    None => {
                        let (tx, rx) = std::sync::mpsc::sync_channel::<stream::StreamFrame>(2);
                        (tx, Some(rx), Arc::new(AtomicBool::new(false)), Arc::new(AtomicI64::new(-1)))
                    }
                };
                if keep.is_none() {
                    let enc = stream::BufEncoder::new(sp.ow, sp.oh, so.fps, so.vbr_kbps, so.hevc, so.iframe_s)?;
                    c.benc = Some(enc);
                    c.srx = rx_new;
                }
                let ssh = Arc::new(StreamShared {
                    tx,
                    active: active.clone(),
                    rot: sp.rot,
                    cx: sp.cx as usize,
                    cy: sp.cy as usize,
                    cw: sp.cw as usize,
                    ch: sp.ch as usize,
                    ow: sp.ow as usize,
                    oh: sp.oh as usize,
                    first_ts,
                });
                let ssp = Arc::into_raw(ssh);
                c.ss = ssp;
                c.lis_s = Box::new(ImgListener { context: ssp as *mut c_void, on_image_available: Some(on_stream) });
                if AImageReader_new(sp.sw, sp.sh, FMT_YUV, 4, &mut c.rd_s) != 0 || c.rd_s.is_null() {
                    return Err(format!("Không tạo được reader stream {}x{}", sp.sw, sp.sh));
                }
                AImageReader_setImageListener(c.rd_s, &mut *c.lis_s);
                AImageReader_getWindow(c.rd_s, &mut win_st);
                if win_st.is_null() {
                    return Err("Không lấy được surface stream".into());
                }
                c.sactive = active;
            }

            let st = ACameraManager_openCamera(c.mgr, id.as_ptr(), &mut *c.dev_cb, &mut c.dev);
            if st != 0 || c.dev.is_null() {
                return Err(format!("Mở camera lỗi (mã {})", st));
            }
            if ACaptureSessionOutputContainer_create(&mut c.cont) != 0 {
                return Err("Tạo output container lỗi".into());
            }
            ACaptureSessionOutput_create(win_p, &mut c.out_p);
            ACaptureSessionOutputContainer_add(c.cont, c.out_p);
            ACameraOutputTarget_create(win_p, &mut c.tgt_p);
            if o.video {
                ACaptureSessionOutput_create(win_x, &mut c.out_v);
                ACaptureSessionOutputContainer_add(c.cont, c.out_v);
                ACameraOutputTarget_create(win_x, &mut c.tgt_v);
            } else if o.stream.is_none() {
                ACaptureSessionOutput_create(win_x, &mut c.out_j);
                ACaptureSessionOutputContainer_add(c.cont, c.out_j);
                ACameraOutputTarget_create(win_x, &mut c.tgt_j);
                if !win_r.is_null() {
                    ACaptureSessionOutput_create(win_r, &mut c.out_r);
                    ACaptureSessionOutputContainer_add(c.cont, c.out_r);
                    ACameraOutputTarget_create(win_r, &mut c.tgt_r);
                    c.raw_ok = true;
                }
            }
            if o.stream.is_some() && !win_st.is_null() {
                ACaptureSessionOutput_create(win_st, &mut c.out_s);
                ACaptureSessionOutputContainer_add(c.cont, c.out_s);
                ACameraOutputTarget_create(win_st, &mut c.tgt_s);
            }
            if o.live && !win_l.is_null() {
                ACaptureSessionOutput_create(win_l, &mut c.out_v);
                ACaptureSessionOutputContainer_add(c.cont, c.out_v);
                ACameraOutputTarget_create(win_l, &mut c.tgt_v);
            }
            let mut st = ACameraDevice_createCaptureSession(c.dev, c.cont, &*c.sess_cb, &mut c.sess);
            if (st != 0 || c.sess.is_null()) && c.raw_ok {
                // máy không cho ghép luồng RAW cùng xem trước + JPEG: bỏ RAW rồi thử lại (vẫn chụp JPEG bình thường)
                ACaptureSessionOutputContainer_remove(c.cont, c.out_r);
                ACaptureSessionOutput_free(c.out_r);
                c.out_r = null_mut();
                ACameraOutputTarget_free(c.tgt_r);
                c.tgt_r = null_mut();
                c.raw_ok = false;
                c.sess = null_mut();
                st = ACameraDevice_createCaptureSession(c.dev, c.cont, &*c.sess_cb, &mut c.sess);
            }
            if st != 0 || c.sess.is_null() {
                return Err(format!("Tạo session lỗi (mã {})", st));
            }
            if o.live {
                if let Some(enc) = c.enc.take() {
                    c.live = Some(video::Live::start(enc, o.dir.clone(), c.info.sensor_ori, o.live_audio, c.sh.live_mode.clone()));
                    if let Some(l) = c.live.as_ref() {
                        if let Ok(mut g) = c.sh.live_tx.lock() {
                            *g = Some(l.sender());
                        }
                    }
                    c.ctl.recording = true;
                }
            }
            c.apply()?;
            if let Some(k) = keep.take() {
                c.sactive = k.active.clone();
                c.streamer = Some(k.streamer);
            }
            Ok(c)
        }
    }

    /// Lấy luồng livestream đang chạy ra khỏi camera (trước khi đóng camera để đổi trước/sau).
    pub fn take_stream_keep(&mut self) -> Option<StreamKeep> {
        let streamer = self.streamer.take()?;
        if self.ss.is_null() {
            self.streamer = Some(streamer);
            return None;
        }
        let ss = unsafe { &*self.ss };
        Some(StreamKeep { tx: ss.tx.clone(), active: ss.active.clone(), first_ts: ss.first_ts.clone(), streamer, ow: ss.ow as i32, oh: ss.oh as i32 })
    }

    fn preview_cb(&self) -> CaptureCb {
        CaptureCb {
            context: self.ctx as *mut c_void,
            on_started: None,
            on_progressed: None,
            on_completed: Some(on_preview_done),
            on_failed: None,
            on_seq_done: None,
            on_seq_abort: None,
            on_buf_lost: None,
        }
    }

    /// Điểm theo toạ độ mảng cảm biến → toạ độ chuẩn hoá 0..1 trên ảnh xem trước đang hiển thị (cắt tỉ lệ, xoay, lật như `convert`).
    fn sensor_to_display(&self, x: f32, y: f32) -> (f32, f32) {
        let c = self.crop();
        let u0 = (x - c[0] as f32) / (c[2] as f32).max(1.0);
        let v0 = (y - c[1] as f32) / (c[3] as f32).max(1.0);
        let pc = self.pcrop;
        let su = (u0 - pc[0]) / pc[2].max(1e-3);
        let sv = (v0 - pc[1]) / pc[3].max(1e-3);
        let (mut dx, dy) = match self.sh.rot {
            90 => (1.0 - sv, su),
            270 => (sv, 1.0 - su),
            180 => (1.0 - su, 1.0 - sv),
            _ => (su, sv),
        };
        if self.sh.mirror {
            dx = 1.0 - dx;
        }
        (dx, dy)
    }

    /// Khuôn mặt còn mới (≤0,7 s) theo toạ độ ảnh xem trước đang hiển thị.
    pub fn faces_display(&self) -> Vec<DispFace> {
        let set = match self.sh.faces.lock() {
            Ok(g) => g,
            Err(_) => return Vec::new(),
        };
        if !matches!(set.t, Some(t) if t.elapsed() < Duration::from_millis(700)) {
            return Vec::new();
        }
        set.faces
            .iter()
            .map(|f| {
                let p0 = self.sensor_to_display(f.rect[0] as f32, f.rect[1] as f32);
                let p1 = self.sensor_to_display(f.rect[2] as f32, f.rect[3] as f32);
                let rect = [p0.0.min(p1.0), p0.1.min(p1.1), p0.0.max(p1.0), p0.1.max(p1.1)];
                let eyes = f.eyes.map(|e| {
                    let a = self.sensor_to_display(e[0] as f32, e[1] as f32);
                    let b = self.sensor_to_display(e[2] as f32, e[3] as f32);
                    [a.0, a.1, b.0, b.1]
                });
                let mouth = f.mouth.map(|m| {
                    let a = self.sensor_to_display(m[0] as f32, m[1] as f32);
                    [a.0, a.1]
                });
                DispFace { rect, eyes, mouth }
            })
            .collect()
    }

    /// Điểm lấy nét: giữa hai mắt (nếu có) hoặc tâm khuôn mặt lớn nhất, theo toạ độ mảng cảm biến.
    pub fn best_face_point(&self) -> Option<(f32, f32)> {
        let set = self.sh.faces.lock().ok()?;
        if !matches!(set.t, Some(t) if t.elapsed() < Duration::from_millis(700)) {
            return None;
        }
        let f = set.faces.iter().max_by_key(|f| (f.rect[2] - f.rect[0]).max(0) as i64 * (f.rect[3] - f.rect[1]).max(0) as i64)?;
        if let Some(e) = f.eyes {
            return Some(((e[0] + e[2]) as f32 * 0.5, (e[1] + e[3]) as f32 * 0.5));
        }
        Some(((f.rect[0] + f.rect[2]) as f32 * 0.5, (f.rect[1] + f.rect[3]) as f32 * 0.5))
    }

    /// Khuôn mặt lúc bấm chụp, chuẩn hoá theo khung JPEG (hướng cảm biến, chưa xoay) + hướng "xuống" theo điểm ảnh khung đó.
    pub fn faces_for_capture(&self) -> (Vec<crate::portrait::NFace>, (f32, f32)) {
        let down = match self.sh.rot {
            90 => (1.0, 0.0),
            270 => (-1.0, 0.0),
            180 => (0.0, -1.0),
            _ => (0.0, 1.0),
        };
        let c = self.crop();
        let mut out: Vec<crate::portrait::NFace> = Vec::new();
        if let Ok(set) = self.sh.faces.lock() {
            if matches!(set.t, Some(t) if t.elapsed() < Duration::from_millis(1500)) {
                for f in set.faces.iter() {
                    let nx = |x: i32| ((x - c[0]) as f32 / c[2].max(1) as f32).clamp(0.0, 1.0);
                    let ny = |y: i32| ((y - c[1]) as f32 / c[3].max(1) as f32).clamp(0.0, 1.0);
                    out.push(crate::portrait::NFace { rect: [nx(f.rect[0]), ny(f.rect[1]), nx(f.rect[2]), ny(f.rect[3])] });
                }
            }
        }
        (out, down)
    }

    /// Đặt vùng lấy nét/đo sáng tại điểm (toạ độ mảng cảm biến); bỏ qua nếu dịch chuyển nhỏ để AF không giật.
    pub fn set_af_sensor(&mut self, x: f32, y: f32) {
        let c = self.crop();
        let nx = ((x - c[0] as f32) / (c[2] as f32).max(1.0)).clamp(0.0, 1.0);
        let ny = ((y - c[1] as f32) / (c[3] as f32).max(1.0)).clamp(0.0, 1.0);
        if let Some((ox, oy)) = self.ctl.af {
            if (ox - nx).abs() < 0.02 && (oy - ny).abs() < 0.02 {
                return;
            }
        }
        self.ctl.af = Some((nx, ny));
        let _ = self.apply();
    }

    pub fn clear_af(&mut self) {
        if self.ctl.af.is_some() {
            self.ctl.af = None;
            let _ = self.apply();
        }
    }

    /// Đang trong thời gian chạm lấy nét thủ công (không để theo dõi khuôn mặt ghi đè).
    pub fn tap_focus_active(&self) -> bool {
        self.af_until.is_some()
    }

    fn capture_cb(&self) -> CaptureCb {
        CaptureCb {
            context: self.ctx as *mut c_void,
            on_started: None,
            on_progressed: None,
            on_completed: Some(on_capture_done),
            on_failed: None,
            on_seq_done: None,
            on_seq_abort: None,
            on_buf_lost: None,
        }
    }

    pub fn is_lost(&self) -> bool {
        self.sh.lost.load(Ordering::SeqCst)
    }

    pub fn take_shots(&self) -> Vec<Vec<u8>> {
        match self.sh.shots.lock() {
            Ok(mut v) => std::mem::take(&mut *v),
            Err(_) => Vec::new(),
        }
    }

    fn crop(&self) -> [i32; 4] {
        let a = self.info.act;
        let z = self.ctl.zoom.clamp(1.0, self.info.max_zoom.max(1.0));
        let cw = ((a[2] as f32 / z) as i32).max(16) & !1;
        let ch = ((a[3] as f32 / z) as i32).max(16) & !1;
        [a[0] + (a[2] - cw) / 2, a[1] + (a[3] - ch) / 2, cw, ch]
    }

    fn region(&self, nx: f32, ny: f32) -> [i32; 5] {
        let a = self.info.act;
        let c = self.crop();
        let cx = c[0] + (nx.clamp(0.0, 1.0) * c[2] as f32) as i32;
        let cy = c[1] + (ny.clamp(0.0, 1.0) * c[3] as f32) as i32;
        let half = (c[2].min(c[3]) as f32 * 0.1) as i32;
        let x0 = (cx - half).max(a[0]);
        let y0 = (cy - half).max(a[1]);
        let x1 = (cx + half).min(a[0] + a[2] - 1);
        let y1 = (cy + half).min(a[1] + a[3] - 1);
        [x0, y0, x1, y1, 1000]
    }

    unsafe fn make_req(&self, template: c_int, still: bool) -> Result<*mut ACaptureRequest, String> {
        let mut r: *mut ACaptureRequest = null_mut();
        if ACameraDevice_createCaptureRequest(self.dev, template, &mut r) != 0 || r.is_null() {
            return Err("Tạo request lỗi".into());
        }
        let set8 = |tag: u32, v: u8| {
            ACaptureRequest_setEntry_u8(r, tag, 1, &v);
        };
        let set32 = |tag: u32, v: &[i32]| {
            ACaptureRequest_setEntry_i32(r, tag, v.len() as u32, v.as_ptr());
        };
        set8(T_AE_MODE, 1);
        set8(T_AF_MODE, if self.video && !still { 3 } else { 4 });
        set8(T_AE_LOCK, self.ctl.ae_lock as u8);
        set8(T_AWB_LOCK, self.ctl.awb_lock as u8);
        if self.ctl.faces && self.face_mode > 0 {
            set8(T_FACE_MODE, self.face_mode);
        }
        set8(T_FLASH_MODE, if self.ctl.torch && self.info.has_flash { 2 } else { 0 });
        set32(T_CROP, &self.crop());
        if let Some((x, y)) = self.ctl.af {
            let reg = self.region(x, y);
            set32(T_AF_REGIONS, &reg);
            set32(T_AE_REGIONS, &reg);
        }
        if self.video {
            let f = self.vfps.max(15);
            set32(T_AE_FPS, &[if self.ctl.low_fps { 15 } else { f }, f]);
            match self.ctl.eis {
                1 | 2 => set8(T_VSTAB, 1),
                3 => set8(T_LENS_OIS, 1),
                _ => {}
            }
        } else if self.ctl.night && self.info.ev_step > 0.0 {
            let ec = ((1.5 / self.info.ev_step).round() as i32).clamp(self.info.ev_min, self.info.ev_max);
            if ec != 0 {
                set32(T_AE_COMP, &[ec]);
            }
            set8(T_NR_MODE, 2);
        }
        Ok(r)
    }

    /// Dựng lại request lặp (xem trước/quay) theo trạng thái điều khiển hiện tại.
    pub fn apply(&mut self) -> Result<(), String> {
        unsafe {
            if self.sess.is_null() || self.dev.is_null() {
                return Err("Camera chưa sẵn sàng".into());
            }
            let tpl = if self.video { TEMPLATE_RECORD } else { TEMPLATE_PREVIEW };
            let r = self.make_req(tpl, false)?;
            ACaptureRequest_addTarget(r, self.tgt_p);
            if !self.tgt_s.is_null() {
                ACaptureRequest_addTarget(r, self.tgt_s);
            }
            if self.ctl.recording && !self.tgt_v.is_null() {
                ACaptureRequest_addTarget(r, self.tgt_v);
            }
            let mut rr = r;
            // có callback kết quả (đọc khuôn mặt) chỉ khi chế độ chân dung đang bật; còn lại giữ null như trước
            let mut pcb = self.preview_cb();
            let cbp: *mut c_void = if self.ctl.faces && self.face_mode > 0 { &mut pcb as *mut CaptureCb as *mut c_void } else { null_mut() };
            let st = ACameraCaptureSession_setRepeatingRequest(self.sess, cbp, 1, &mut rr, null_mut());
            if !self.req_p.is_null() {
                ACaptureRequest_free(self.req_p);
            }
            self.req_p = r;
            if st != 0 {
                return Err(format!("Bật xem trước lỗi (mã {})", st));
            }
            Ok(())
        }
    }

    pub fn set_zoom(&mut self, z: f32) {
        let nz = z.clamp(1.0, self.info.max_zoom.max(1.0));
        if (nz - self.ctl.zoom).abs() < 1e-4 {
            return;
        }
        self.ctl.zoom = nz;
        let _ = self.apply();
    }

    /// Gửi một yêu cầu một lần (không lặp) với AF_TRIGGER = trig (1 = bắt đầu, 2 = huỷ).
    unsafe fn af_trigger(&mut self, trig: u8) {
        let tpl = if self.video { TEMPLATE_RECORD } else { TEMPLATE_PREVIEW };
        if let Ok(mut r) = self.make_req(tpl, false) {
            ACaptureRequest_addTarget(r, self.tgt_p);
            ACaptureRequest_setEntry_u8(r, T_AF_TRIGGER, 1, &trig);
            ACameraCaptureSession_capture(self.sess, null_mut(), 1, &mut r, null_mut());
            ACaptureRequest_free(r);
        }
    }

    /// Chạm lấy nét: (nx,ny) là toạ độ chuẩn hoá 0..1 trong khung cảm biến (đã tính vùng crop).
    /// Huỷ khoá cũ rồi mới bắt đầu quét mới; sau ~4 giây tự trả về AF liên tục (xem focus_tick).
    pub fn focus_at(&mut self, nx: f32, ny: f32) {
        let nx = self.pcrop[0] + nx.clamp(0.0, 1.0) * self.pcrop[2];
        let ny = self.pcrop[1] + ny.clamp(0.0, 1.0) * self.pcrop[3];
        self.ctl.af = Some((nx, ny));
        let _ = self.apply();
        if self.sess.is_null() {
            return;
        }
        unsafe {
            self.af_trigger(2);
            self.af_trigger(1);
        }
        self.af_until = Some(Instant::now() + Duration::from_secs(4));
    }

    /// Khoá lấy nét tại vị trí hiện tại (AF_TRIGGER_START ở chế độ liên tục giữ nguyên ống kính cho tới khi nhả).
    pub fn af_lock(&mut self) {
        if !self.sess.is_null() && !self.dev.is_null() {
            unsafe {
                self.af_trigger(1);
            }
        }
    }

    /// Nhả khoá lấy nét để AF liên tục chạy lại.
    pub fn af_unlock(&mut self) {
        if !self.sess.is_null() && !self.dev.is_null() {
            unsafe {
                self.af_trigger(2);
            }
        }
    }

    /// Gọi định kỳ: hết hạn chạm lấy nét thì bỏ vùng AF/AE, huỷ khoá AF. Trước đây vùng này và khoá AF
    /// giữ mãi sau lần chạm đầu → máy không lấy nét lại khi cảnh đổi, đo sáng kẹt ở một điểm.
    pub fn focus_tick(&mut self) {
        if let Some(t) = self.af_until {
            if Instant::now() >= t {
                self.af_until = None;
                self.ctl.af = None;
                if !self.sess.is_null() && !self.dev.is_null() {
                    unsafe {
                        self.af_trigger(2);
                    }
                    let _ = self.apply();
                }
            }
        }
    }

    /// Chụp 1 ảnh JPEG; ảnh về qua take_shots().
    pub fn shoot(&self) -> Result<(), String> {
        if self.video || self.tgt_j.is_null() {
            return Err("Đang ở chế độ video".into());
        }
        unsafe {
            let mut req = self.make_req(TEMPLATE_STILL, true)?;
            ACaptureRequest_addTarget(req, self.tgt_j);
            ACaptureRequest_setEntry_u8(req, T_JPEG_QUALITY, 1, &self.jpeg_q);
            let o: i32 = self.info.sensor_ori;
            ACaptureRequest_setEntry_i32(req, T_JPEG_ORIENTATION, 1, &o);
            self.sh.torch_shot.store(self.ctl.torch && self.info.has_flash, Ordering::SeqCst);
            if let Ok(mut v) = self.sh.metas.lock() {
                v.clear();
            }
            let mut cb = self.capture_cb();
            let st = ACameraCaptureSession_capture(self.sess, &mut cb as *mut CaptureCb as *mut c_void, 1, &mut req, null_mut());
            ACaptureRequest_free(req);
            if st != 0 {
                return Err(format!("Chụp lỗi (mã {})", st));
            }
            Ok(())
        }
    }

    /// Chụp JPEG + RAW cùng một yêu cầu (một lần phơi sáng): JPEG về `shots`, RAW về `raws`, kết quả chụp về `raw_metas`.
    pub fn shoot_raw(&self) -> Result<(), String> {
        if self.video || self.tgt_j.is_null() || self.tgt_r.is_null() || !self.raw_ok {
            return Err("RAW không khả dụng".into());
        }
        unsafe {
            let mut req = self.make_req(TEMPLATE_STILL, true)?;
            ACaptureRequest_addTarget(req, self.tgt_j);
            ACaptureRequest_addTarget(req, self.tgt_r);
            ACaptureRequest_setEntry_u8(req, T_JPEG_QUALITY, 1, &self.jpeg_q);
            let o: i32 = self.info.sensor_ori;
            ACaptureRequest_setEntry_i32(req, T_JPEG_ORIENTATION, 1, &o);
            self.sh.torch_shot.store(self.ctl.torch && self.info.has_flash, Ordering::SeqCst);
            if let Ok(mut v) = self.sh.metas.lock() {
                v.clear();
            }
            self.sh.raw_armed.fetch_add(1, Ordering::SeqCst);
            let mut cb = self.capture_cb();
            let st = ACameraCaptureSession_capture(self.sess, &mut cb as *mut CaptureCb as *mut c_void, 1, &mut req, null_mut());
            ACaptureRequest_free(req);
            if st != 0 {
                let _ = self.sh.raw_armed.fetch_update(Ordering::SeqCst, Ordering::SeqCst, |v| if v > 0 { Some(v - 1) } else { None });
                return Err(format!("Chụp RAW lỗi (mã {})", st));
            }
            Ok(())
        }
    }

    pub fn burst_ok(&self) -> bool {
        !self.video && !self.tgt_j.is_null() && !self.sess.is_null()
    }

    /// Chụp loạt `n` ảnh JPEG liên tiếp, khoá phơi sáng và cân bằng trắng để các khung giống nhau (gộp bằng burst::fuse).
    pub fn shoot_burst(&self, n: usize) -> Result<(), String> {
        if !self.burst_ok() {
            return Err("Không chụp loạt được".into());
        }
        let n = n.clamp(2, 8);
        unsafe {
            let mut reqs: Vec<*mut ACaptureRequest> = Vec::with_capacity(n);
            for _ in 0..n {
                let r = match self.make_req(TEMPLATE_STILL, true) {
                    Ok(r) => r,
                    Err(e) => {
                        for q in reqs.iter() {
                            ACaptureRequest_free(*q);
                        }
                        return Err(e);
                    }
                };
                ACaptureRequest_addTarget(r, self.tgt_j);
                ACaptureRequest_setEntry_u8(r, T_JPEG_QUALITY, 1, &self.jpeg_q);
                let o: i32 = self.info.sensor_ori;
                ACaptureRequest_setEntry_i32(r, T_JPEG_ORIENTATION, 1, &o);
                let one: u8 = 1;
                ACaptureRequest_setEntry_u8(r, T_AE_LOCK, 1, &one);
                ACaptureRequest_setEntry_u8(r, T_AWB_LOCK, 1, &one);
                reqs.push(r);
            }
            self.sh.torch_shot.store(self.ctl.torch && self.info.has_flash, Ordering::SeqCst);
            if let Ok(mut v) = self.sh.metas.lock() {
                v.clear();
            }
            let mut cb = self.capture_cb();
            let st = ACameraCaptureSession_capture(self.sess, &mut cb as *mut CaptureCb as *mut c_void, reqs.len() as i32, reqs.as_mut_ptr(), null_mut());
            for r in reqs.iter() {
                ACaptureRequest_free(*r);
            }
            if st != 0 {
                return Err(format!("Chụp loạt lỗi (mã {})", st));
            }
            Ok(())
        }
    }

    pub fn hdr_ok(&self) -> bool {
        !self.video && self.info.ev_max > self.info.ev_min && self.info.ev_step > 0.0
    }

    /// Chụp 3 ảnh -2/0/+2 EV (khoá cân bằng trắng) để ghép HDR.
    pub fn shoot_hdr(&self) -> Result<(), String> {
        if !self.hdr_ok() || self.tgt_j.is_null() {
            return Err("Máy không chụp HDR được".into());
        }
        unsafe {
            let mut reqs: [*mut ACaptureRequest; 3] = [null_mut(); 3];
            let evs = [-2.0f32, 0.0, 2.0];
            for (i, ev) in evs.iter().enumerate() {
                let r = self.make_req(TEMPLATE_STILL, true)?;
                ACaptureRequest_addTarget(r, self.tgt_j);
                ACaptureRequest_setEntry_u8(r, T_JPEG_QUALITY, 1, &self.jpeg_q);
                let o: i32 = self.info.sensor_ori;
                ACaptureRequest_setEntry_i32(r, T_JPEG_ORIENTATION, 1, &o);
                let one: u8 = 1;
                ACaptureRequest_setEntry_u8(r, T_AWB_LOCK, 1, &one);
                let idx = ((*ev / self.info.ev_step).round() as i32).clamp(self.info.ev_min, self.info.ev_max);
                ACaptureRequest_setEntry_i32(r, T_AE_COMP, 1, &idx);
                reqs[i] = r;
            }
            self.sh.torch_shot.store(self.ctl.torch && self.info.has_flash, Ordering::SeqCst);
            if let Ok(mut v) = self.sh.metas.lock() {
                v.clear();
            }
            let mut cb = self.capture_cb();
            let st = ACameraCaptureSession_capture(self.sess, &mut cb as *mut CaptureCb as *mut c_void, 3, reqs.as_mut_ptr(), null_mut());
            for r in reqs.iter() {
                if !r.is_null() {
                    ACaptureRequest_free(*r);
                }
            }
            if st != 0 {
                return Err(format!("Chụp HDR lỗi (mã {})", st));
            }
            Ok(())
        }
    }

    pub fn start_rec(&mut self, audio: bool) -> Result<(), String> {
        let enc = self.enc.take().ok_or_else(|| "Chưa có bộ mã hóa (mở lại camera)".to_string())?;
        let _ = std::fs::create_dir_all(&self.dir);
        let path = self.dir.join(format!("VID_{}.mp4", rtime()));
        let r = video::Recorder::start(enc, path, audio, self.info.sensor_ori)?;
        self.rec = Some(r);
        self.ctl.recording = true;
        self.apply()
    }

    /// Dừng quay. Sau khi dừng phải mở lại camera (bộ mã hóa đã dùng xong).
    pub fn stop_rec(&mut self) -> Result<PathBuf, String> {
        self.ctl.recording = false;
        let _ = self.apply();
        match self.rec.take() {
            Some(r) => r.stop(),
            None => Err("Không đang quay".into()),
        }
    }

    /// Live: đánh dấu thời điểm bấm chụp để cắt clip (trước/sau ~1,5 giây).
    pub fn live_mark(&self) -> bool {
        match &self.live {
            Some(l) => {
                self.sh.live_armed.fetch_add(1, Ordering::SeqCst);
                l.mark();
                true
            }
            None => false,
        }
    }

    /// Lệnh chụp Live vừa bấm bị lỗi: bỏ lần đánh dấu gần nhất để không lệch mốc của các lần sau.
    pub fn live_unmark(&self) {
        let _ = self.sh.live_armed.fetch_update(Ordering::SeqCst, Ordering::SeqCst, |v| if v > 0 { Some(v - 1) } else { None });
        if let Some(l) = &self.live {
            l.cancel();
        }
    }

    pub fn take_clips(&self) -> Vec<video::ClipResult> {
        match &self.live {
            Some(l) => l.take(),
            None => Vec::new(),
        }
    }

    pub fn has_live(&self) -> bool {
        self.live.is_some()
    }

    /// Bắt đầu livestream: bộ mã hóa + luồng khung chuyển cho Streamer. Dừng xong phải mở lại camera.
    pub fn start_stream(&mut self, p: stream::StreamParams, jvm: export::Jvm) -> Result<(), String> {
        let enc = self.benc.take().ok_or_else(|| "Chưa có bộ mã hóa stream (mở lại camera)".to_string())?;
        let rx = self.srx.take().ok_or_else(|| "Chưa có luồng khung stream".to_string())?;
        self.streamer = Some(stream::Streamer::start(enc, rx, self.sactive.clone(), p, jvm));
        Ok(())
    }

    pub fn stop_stream(&mut self) {
        self.sactive.store(false, Ordering::SeqCst);
        if let Some(s) = self.streamer.take() {
            s.stop();
        }
    }

    pub fn is_streaming(&self) -> bool {
        self.streamer.is_some()
    }

    pub fn stream_stats(&self) -> Option<Arc<stream::Stats>> {
        self.streamer.as_ref().map(|s| s.stats.clone())
    }

    pub fn stream_t0(&self) -> Option<Instant> {
        self.streamer.as_ref().map(|s| s.t0)
    }

    pub fn rec_elapsed(&self) -> Option<Duration> {
        self.rec.as_ref().map(|r| r.t0.elapsed())
    }
}

impl Drop for Camera {
    fn drop(&mut self) {
        unsafe {
            self.sh.closing.store(true, Ordering::SeqCst);
            if let Some(s) = self.streamer.take() {
                self.sactive.store(false, Ordering::SeqCst);
                s.stop();
            }
            if let Some(r) = self.rec.take() {
                let _ = r.stop();
            }
            if !self.sess.is_null() {
                ACameraCaptureSession_stopRepeating(self.sess);
                ACameraCaptureSession_close(self.sess);
            }
            if !self.dev.is_null() {
                ACameraDevice_close(self.dev);
            }
            self.live = None;
            if !self.req_p.is_null() {
                ACaptureRequest_free(self.req_p);
            }
            for t in [self.tgt_p, self.tgt_j, self.tgt_v, self.tgt_s, self.tgt_r] {
                if !t.is_null() {
                    ACameraOutputTarget_free(t);
                }
            }
            for o in [self.out_p, self.out_j, self.out_v, self.out_s, self.out_r] {
                if !o.is_null() {
                    ACaptureSessionOutput_free(o);
                }
            }
            if !self.cont.is_null() {
                ACaptureSessionOutputContainer_free(self.cont);
            }
            if !self.rd_p.is_null() {
                AImageReader_delete(self.rd_p);
            }
            if !self.rd_j.is_null() {
                AImageReader_delete(self.rd_j);
            }
            if !self.rd_s.is_null() {
                AImageReader_delete(self.rd_s);
            }
            if !self.rd_r.is_null() {
                AImageReader_delete(self.rd_r);
            }
            self.benc = None;
            self.srx = None;
            if !self.ss.is_null() {
                drop(Arc::from_raw(self.ss));
            }
            self.enc = None;
            if !self.mgr.is_null() {
                ACameraManager_delete(self.mgr);
            }
            if !self.ctx.is_null() {
                drop(Arc::from_raw(self.ctx));
            }
        }
    }
}
