pub mod color;
pub mod cube;
pub mod engine;
pub mod profile;
pub mod saved;
pub mod sha256;
pub mod transfer;

use std::fmt;

#[derive(Debug)]
pub enum Error {
    Io(String),
    Write(String),
    NotIcc(String),
    NotMonitor(String),
    NotRgb(String),
    Unsupported(String),
    Lcms(String),
    BadOption(String),
    Gamut(String),
    NotSaved(String),
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        match self {
            Error::Io(s) => write!(f, "파일을 읽을 수 없습니다: {s}"),
            Error::Write(s) => write!(f, "파일을 쓸 수 없습니다: {s}"),
            Error::NotIcc(s) | Error::NotMonitor(s) | Error::NotRgb(s) => write!(f, "{s}"),
            Error::Unsupported(s) => write!(f, "지원하지 않는 프로파일입니다: {s}"),
            Error::Lcms(s) => write!(f, "프로파일을 열 수 없습니다: {s}"),
            Error::Gamut(s) => write!(f, "{s}"),
            Error::NotSaved(s) => write!(f, "Calibrite PROFILER가 저장한 프로파일과 다릅니다: {s}"),
            Error::BadOption(s) => write!(f, "잘못된 옵션입니다: {s}"),
        }
    }
}

impl std::error::Error for Error {}

pub type Result<T> = std::result::Result<T, Error>;

use color::{bradford, d65, mul, rec709_to_xyz, Vec3, D50_PCS};
use engine::Engine;
use profile::MonitorProfile;
use transfer::{eotf, Trc};

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum WhiteMode {
    Relative,
    Absolute,
}

#[derive(Clone, Debug)]
pub struct Options {
    pub size: usize,
    pub trc: Trc,
    pub white: WhiteMode,
    pub vcgt: bool,
}

impl Default for Options {
    fn default() -> Options {
        Options { size: 33, trc: Trc::Bt1886, white: WhiteMode::Relative, vcgt: true }
    }
}

pub struct Lut {
    pub size: usize,
    /// 빨강이 가장 빨리 바뀐다: 색인 = r + N·g + N²·b.
    pub rgb: Vec<Vec3>,
    pub lb: f64,
    pub clipped: usize,
    pub not_converged: usize,
    pub vcgt_applied: bool,
    pub abs_scale: Option<f64>,
}

/// 검은색 비율 lb는 0 이상 1 미만의 유한한 수여야 BT.1886 곡선을 셀 수 있다.
fn check_lb(lb: f64) -> Result<()> {
    if lb.is_finite() && (0.0..1.0).contains(&lb) { return Ok(()); }
    Err(Error::Unsupported(format!("검은색 비율 lb={lb}가 0 이상 1 미만이 아닙니다")))
}

/// 유한하지 않은 값이 든 LUT는 내보내지 않는다.
fn check_finite(rgb: &[Vec3], k: Option<f64>) -> Result<()> {
    if rgb.iter().flatten().all(|v| v.is_finite()) && k.map_or(true, f64::is_finite) { return Ok(()); }
    Err(Error::Unsupported("계산 결과에 유한하지 않은 값(NaN 또는 무한대)이 있어 LUT를 만들지 않습니다".into()))
}

pub fn build_lut(p: &MonitorProfile, o: &Options) -> Result<Lut> {
    let n = o.size;
    if ![17, 33, 65].contains(&n) {
        return Err(Error::BadOption(format!("LUT 크기는 17, 33, 65 중 하나여야 합니다: {n}")));
    }
    let e = Engine::new(p)?;
    let (b, w) = e.black_white_y();
    let lb = b / w;
    check_lb(lb)?;
    let (white_map, abs_scale) = match o.white {
        WhiteMode::Relative => (bradford(d65(), D50_PCS), None),
        WhiteMode::Absolute => {
            let m = p.to_d50();
            // k·D65의 역변환이 수렴(잔차 ≤ 1e-6)하면 색역 안으로 보고 k를 올리고, 아니면 내린다. k는 그 판정 기준까지만 정확하다.
            let inside = |k: f64| e.inverse(&[mul(&m, d65().map(|c| c * k))])[0].converged;
            let k = if inside(1.0) { 1.0 } else {
                let (mut lo, mut hi, mut found) = (0.0, 1.0, false);
                while hi - lo > 1e-12 {
                    let mid = 0.5 * (lo + hi);
                    if inside(mid) { lo = mid; found = true } else { hi = mid }
                }
                if !found {
                    return Err(Error::Gamut("절대 흰색(D65)을 이 모니터 색역 안에 맞출 수 없습니다".into()));
                }
                lo
            };
            (m, Some(k))
        }
    };
    let k = abs_scale.unwrap_or(1.0);
    let rec709 = rec709_to_xyz();
    let s = (n - 1) as f64;
    let pcs: Vec<Vec3> = (0..n * n * n).map(|i| {
        let lin = [i % n, i / n % n, i / (n * n)].map(|c| eotf(o.trc, c as f64 / s, lb));
        mul(&white_map, mul(&rec709, lin).map(|c| c * k))
    }).collect();
    let inv = e.inverse(&pcs);
    let clipped = inv.iter().filter(|x| x.clipped).count();
    let not_converged = inv.iter().filter(|x| !x.converged).count();
    let vcgt = if o.vcgt { p.vcgt() } else { None };
    let rgb: Vec<Vec3> = inv.iter().map(|x| match &vcgt { Some(v) => v.apply(x.rgb), None => x.rgb }).collect();
    check_finite(&rgb, abs_scale)?;
    Ok(Lut { size: n, rgb, lb, clipped, not_converged, vcgt_applied: vcgt.is_some(), abs_scale })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lb_guard() {
        for lb in [0.0, 0.0011, 0.999] { assert!(check_lb(lb).is_ok(), "{lb}"); }
        for lb in [-1e-9, 1.0, 2.0, f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
            let e = check_lb(lb).unwrap_err().to_string();
            assert!(e.contains("lb=") && !e.contains('\n'), "{lb}: {e}");
        }
    }

    #[test]
    fn finite_guard() {
        assert!(check_finite(&[[0.0, 0.5, 1.0]], Some(0.99)).is_ok());
        assert!(check_finite(&[[0.0, f64::NAN, 1.0]], None).is_err());
        assert!(check_finite(&[[0.0, 0.5, f64::INFINITY]], None).is_err());
        assert!(check_finite(&[[0.0, 0.5, 1.0]], Some(f64::NAN)).is_err());
    }
}
