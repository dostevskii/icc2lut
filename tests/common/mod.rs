#![allow(dead_code)]
use icc2lut::color::Vec3;
/// 시험용으로 만든 가상 프로파일이다(testdata/make_profiles.py). 실제 모니터를 잰 것이 아니다.
pub const SYNTH_A: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/testdata/synthetic_a.icc");
pub const SYNTH_B: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/testdata/synthetic_b.icc");
pub const PRINTER_CMYK: &str = r"C:\Windows\System32\spool\drivers\color\RSWOP.icm";
pub const SRGB_NO_VCGT: &str = r"C:\Windows\System32\spool\drivers\color\sRGB Color Space Profile.icm";

static SEQ: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
/// 병렬 시험끼리 겹치지 않는 접미사 (프로세스 번호 + 호출 순번).
fn unique() -> String {
    format!("{}_{}", std::process::id(), SEQ.fetch_add(1, std::sync::atomic::Ordering::Relaxed))
}

/// 바이트를 temp의 고유한 파일에 쓴다.
pub fn write_temp(name: &str, bytes: &[u8]) -> std::path::PathBuf {
    let path = std::env::temp_dir().join(format!("{}_{name}", unique()));
    std::fs::write(&path, bytes).unwrap();
    path
}

/// 태그표에서 서명으로 (항목 위치, 태그 오프셋, 태그 길이)를 찾는다.
pub fn find_tag(b: &[u8], sig: &[u8; 4]) -> (usize, usize, usize) {
    let be = |o: usize| u32::from_be_bytes(b[o..o + 4].try_into().unwrap()) as usize;
    let n = be(128);
    let e = (0..n).map(|k| 132 + 12 * k).find(|&e| &b[e..e + 4] == sig).unwrap();
    (e, be(e + 4), be(e + 8))
}

/// vcgt 서명을 xcgt로 바꾼 Calibrite 사본.
pub fn calibrite_without_vcgt() -> std::path::PathBuf {
    let mut b = std::fs::read(SYNTH_A).unwrap();
    let (e, _, _) = find_tag(&b, b"vcgt");
    b[e..e + 4].copy_from_slice(b"xcgt");
    write_temp("icc2lut_no_vcgt.icc", &b)
}

/// 한글과 위첨자가 든 폴더에 Calibrite 사본을 둔다.
pub fn calibrite_in_non_ascii_dir() -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!("icc2lut 시험²_{}", unique()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("synthetic_a.icc");
    std::fs::copy(SYNTH_A, &path).unwrap();
    path
}

/// n^3 격자, red가 가장 빠르다: index = r + n*g + n*n*b, 값 k/(n-1).
pub fn grid(n: usize) -> Vec<Vec3> {
    let s = (n - 1) as f64;
    (0..n * n * n).map(|i| [(i % n) as f64 / s, (i / n % n) as f64 / s, (i / (n * n)) as f64 / s]).collect()
}

/// PCS XYZ(D50, Y=1 기준) 두 점의 ΔE2000.
pub fn delta_e2000(a: Vec3, b: Vec3) -> f64 {
    use lcms2::*;
    let d50 = CIEXYZ { X: 0.9642, Y: 1.0, Z: 0.8249 };
    let lab = |v: Vec3| CIEXYZ { X: v[0], Y: v[1], Z: v[2] }.to_lab(&d50);
    lab(a).cie2000_delta_e(&lab(b), 1.0, 1.0, 1.0)
}

/// Relative 목표 PCS를 build_lut과 따로 다시 계산한다 (red가 가장 빠름).
pub fn targets_relative(p: &icc2lut::profile::MonitorProfile, n: usize) -> Vec<Vec3> {
    use icc2lut::color::*;
    use icc2lut::transfer::{eotf, Trc};
    let (b, w) = icc2lut::engine::Engine::new(p).unwrap().black_white_y();
    let lb = b / w;
    let m = matmul(&bradford(d65(), D50_PCS), &rec709_to_xyz());
    grid(n).into_iter().map(|s| mul(&m, [eotf(Trc::Bt1886, s[0], lb), eotf(Trc::Bt1886, s[1], lb), eotf(Trc::Bt1886, s[2], lb)])).collect()
}
