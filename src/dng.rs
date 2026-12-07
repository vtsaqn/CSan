//! Ghi tệp DNG từ khung RAW_SENSOR của Camera2. NDK không có DngCreator nên tự dựng TIFF: một IFD duy nhất chứa ảnh CFA 16 bit
//! chưa nén cùng các thẻ DNG tối thiểu (ma trận màu, mức đen/trắng, cân bằng trắng lúc chụp, hướng ảnh).
//! Chưa có: bản xem trước nhúng, bản đồ bóng mờ ống kính (GainMap), hồ sơ nhiễu, vùng hoạt động (ActiveArea).
use std::path::Path;

pub struct DngIn<'a> {
    pub w: usize,
    pub h: usize,
    /// w*h mẫu 16 bit little-endian, đóng gói chặt (không có đệm cuối hàng)
    pub data: &'a [u8],
    /// Android SENSOR_INFO_COLOR_FILTER_ARRANGEMENT: 0 RGGB, 1 GRBG, 2 GBRG, 3 BGGR
    pub cfa: i32,
    pub white: i32,
    pub black: [i32; 4],
    /// CalibrationIlluminant1 (theo EXIF LightSource; 21 = D65)
    pub ill1: i32,
    /// SENSOR_COLOR_TRANSFORM1 (XYZ → cảm biến chuẩn, 9 số) hoặc rỗng
    pub color1: &'a [f64],
    /// SENSOR_CALIBRATION_TRANSFORM1 (9 số) hoặc rỗng
    pub cal1: &'a [f64],
    /// SENSOR_FORWARD_MATRIX1 (9 số) hoặc rỗng
    pub fwd1: &'a [f64],
    /// SENSOR_NEUTRAL_COLOR_POINT lúc chụp (3 số) hoặc rỗng
    pub neutral: &'a [f64],
    pub make: &'a str,
    pub model: &'a str,
    /// góc cần xoay theo chiều kim đồng hồ để ảnh đứng (độ)
    pub orientation_deg: i32,
}

/// XYZ (D65) → sRGB tuyến tính: ma trận dự phòng khi máy không báo ma trận màu.
const SRGB_XYZ: [f64; 9] = [3.2406, -1.5372, -0.4986, -0.9689, 1.8758, 0.0415, 0.0557, -0.2040, 1.0570];

struct Ent {
    tag: u16,
    typ: u16,
    count: u32,
    val: Vec<u8>,
}

fn short(tag: u16, v: &[u16]) -> Ent {
    let mut b = Vec::with_capacity(v.len() * 2);
    for x in v {
        b.extend_from_slice(&x.to_le_bytes());
    }
    Ent { tag, typ: 3, count: v.len() as u32, val: b }
}

fn long(tag: u16, v: &[u32]) -> Ent {
    let mut b = Vec::with_capacity(v.len() * 4);
    for x in v {
        b.extend_from_slice(&x.to_le_bytes());
    }
    Ent { tag, typ: 4, count: v.len() as u32, val: b }
}

fn byte(tag: u16, v: &[u8]) -> Ent {
    Ent { tag, typ: 1, count: v.len() as u32, val: v.to_vec() }
}

fn ascii(tag: u16, s: &str) -> Ent {
    let mut b: Vec<u8> = s.bytes().filter(|c| *c != 0).collect();
    b.push(0);
    Ent { tag, typ: 2, count: b.len() as u32, val: b }
}

const DEN: f64 = 1_000_000.0;

fn rational(tag: u16, v: &[f64]) -> Ent {
    let mut b = Vec::with_capacity(v.len() * 8);
    for x in v {
        let n = (x.max(0.0) * DEN).round().min(u32::MAX as f64) as u32;
        b.extend_from_slice(&n.to_le_bytes());
        b.extend_from_slice(&(DEN as u32).to_le_bytes());
    }
    Ent { tag, typ: 5, count: v.len() as u32, val: b }
}

fn srational(tag: u16, v: &[f64]) -> Ent {
    let mut b = Vec::with_capacity(v.len() * 8);
    for x in v {
        let n = (x * DEN).round().clamp(i32::MIN as f64, i32::MAX as f64) as i32;
        b.extend_from_slice(&n.to_le_bytes());
        b.extend_from_slice(&(DEN as i32).to_le_bytes());
    }
    Ent { tag, typ: 10, count: v.len() as u32, val: b }
}

pub fn write(path: &Path, d: &DngIn) -> Result<(), String> {
    if d.w == 0 || d.h == 0 || d.data.len() != d.w * d.h * 2 {
        return Err("Khung RAW sai kích thước".to_string());
    }
    let pat: [u8; 4] = match d.cfa {
        1 => [1, 0, 2, 1],
        2 => [1, 2, 0, 1],
        3 => [2, 1, 1, 0],
        _ => [0, 1, 1, 2],
    };
    let orient: u16 = match d.orientation_deg.rem_euclid(360) {
        90 => 6,
        180 => 3,
        270 => 8,
        _ => 1,
    };
    let color1: Vec<f64> = if d.color1.len() == 9 { d.color1.to_vec() } else { SRGB_XYZ.to_vec() };
    let neutral: Vec<f64> = if d.neutral.len() == 3 && d.neutral.iter().all(|v| *v > 0.0) { d.neutral.to_vec() } else { vec![1.0, 1.0, 1.0] };
    let black: Vec<u16> = d.black.iter().map(|v| (*v).clamp(0, 65535) as u16).collect();
    let mut e: Vec<Ent> = vec![
        long(254, &[0]),
        long(256, &[d.w as u32]),
        long(257, &[d.h as u32]),
        short(258, &[16]),
        short(259, &[1]),
        short(262, &[32803]),
        ascii(271, d.make),
        ascii(272, d.model),
        long(273, &[0]), // StripOffsets: điền sau khi biết bố cục
        short(274, &[orient]),
        short(277, &[1]),
        long(278, &[d.h as u32]),
        long(279, &[(d.w * d.h * 2) as u32]),
        short(284, &[1]),
        ascii(305, "CSar"),
        short(33421, &[2, 2]),
        byte(33422, &pat),
        byte(50706, &[1, 4, 0, 0]),
        byte(50707, &[1, 1, 0, 0]),
        ascii(50708, &format!("{} {}", d.make, d.model)),
        byte(50710, &[0, 1, 2]),
        short(50711, &[1]),
        short(50713, &[2, 2]),
        short(50714, &black),
        long(50717, &[d.white.max(1) as u32]),
        srational(50721, &color1),
        rational(50728, &neutral),
        short(50778, &[d.ill1.clamp(0, 255) as u16]),
    ];
    if d.cal1.len() == 9 {
        e.push(srational(50723, d.cal1));
    }
    if d.fwd1.len() == 9 {
        e.push(srational(50964, d.fwd1));
    }
    e.sort_by_key(|x| x.tag);

    let n = e.len();
    let table = 2 + n * 12 + 4;
    let mut ext_size = 0usize;
    for x in &e {
        if x.val.len() > 4 {
            ext_size += (x.val.len() + 1) & !1;
        }
    }
    let data_off = 8 + table + ext_size;
    for x in e.iter_mut() {
        if x.tag == 273 {
            x.val = (data_off as u32).to_le_bytes().to_vec();
        }
    }
    let mut out: Vec<u8> = Vec::with_capacity(data_off + d.data.len());
    out.extend_from_slice(b"II");
    out.extend_from_slice(&42u16.to_le_bytes());
    out.extend_from_slice(&8u32.to_le_bytes());
    out.extend_from_slice(&(n as u16).to_le_bytes());
    let mut ext: Vec<u8> = Vec::with_capacity(ext_size);
    for x in &e {
        out.extend_from_slice(&x.tag.to_le_bytes());
        out.extend_from_slice(&x.typ.to_le_bytes());
        out.extend_from_slice(&x.count.to_le_bytes());
        if x.val.len() <= 4 {
            let mut v = x.val.clone();
            v.resize(4, 0);
            out.extend_from_slice(&v);
        } else {
            let off = 8 + table + ext.len();
            out.extend_from_slice(&(off as u32).to_le_bytes());
            ext.extend_from_slice(&x.val);
            if ext.len() % 2 == 1 {
                ext.push(0);
            }
        }
    }
    out.extend_from_slice(&0u32.to_le_bytes());
    out.extend_from_slice(&ext);
    if out.len() != data_off {
        return Err("Bố cục DNG sai".to_string());
    }
    out.extend_from_slice(d.data);
    std::fs::write(path, out).map_err(|e| format!("Ghi DNG lỗi: {}", e))
}

extern "C" {
    fn __system_property_get(name: *const std::os::raw::c_char, value: *mut std::os::raw::c_char) -> i32;
}

fn prop(name: &str) -> String {
    let c = std::ffi::CString::new(name).unwrap_or_default();
    let mut buf = [0 as std::os::raw::c_char; 92];
    let n = unsafe { __system_property_get(c.as_ptr(), buf.as_mut_ptr()) };
    if n <= 0 {
        return String::new();
    }
    let bytes: Vec<u8> = buf.iter().take(n as usize).map(|b| *b as u8).collect();
    String::from_utf8_lossy(&bytes).to_string()
}

/// (hãng, mẫu máy) của thiết bị, ghi vào DNG.
pub fn device_names() -> (String, String) {
    let mut make = prop("ro.product.manufacturer");
    if make.is_empty() {
        make = "Android".to_string();
    }
    let mut model = prop("ro.product.model");
    if model.is_empty() {
        model = "Camera".to_string();
    }
    (make, model)
}
