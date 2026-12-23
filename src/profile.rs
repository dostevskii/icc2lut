use crate::color::{bradford, inverse, mul, Mat3, Vec3, D50_PCS};
use crate::{Error, Result};
use lcms2::{Profile, Tag, TagSignature};
use std::path::{Path, PathBuf};

pub struct Vcgt([Vec<f64>; 3]);

impl Vcgt {
    pub fn apply(&self, rgb: Vec3) -> Vec3 {
        let mut o = [0.0; 3];
        for c in 0..3 {
            let t = &self.0[c];
            let x = rgb[c].clamp(0.0, 1.0) * (t.len() - 1) as f64;
            let i = (x.floor() as usize).min(t.len() - 2);
            o[c] = t[i] + (t[i + 1] - t[i]) * (x - i as f64);
        }
        o
    }
}

pub struct MonitorProfile {
    path: PathBuf,
    bytes: Vec<u8>,
    lcms: Profile,
    tags: TagTable, // (서명, 오프셋, 길이)
}

fn be32(b: &[u8], o: usize) -> u32 { u32::from_be_bytes([b[o], b[o + 1], b[o + 2], b[o + 3]]) }
fn s15(b: &[u8], o: usize) -> f64 { be32(b, o) as i32 as f64 / 65536.0 }

/// meta(dictType)에 Calibrite=ccProfiler 기록이 있는지. 범위를 넘는 값은 NotIcc.
fn is_calibrite(meta: Option<&[u8]>) -> Result<bool> {
    let bad = || Error::NotIcc("meta 태그가 손상되었습니다".into());
    let Some(t) = meta else { return Ok(false) };
    if t.len() < 16 || &t[..4] != b"dict" { return Ok(false); }
    let (count, size) = (be32(t, 8) as usize, be32(t, 12) as usize);
    if !matches!(size, 16 | 24 | 32) { return Err(bad()); }
    // UTF-16BE "Calibrite"(18바이트), "ccProfiler"(20바이트). 길이가 다른 기록은 읽지 않고 건너뛴다.
    const NAME: [u8; 18] = *b"\0C\0a\0l\0i\0b\0r\0i\0t\0e";
    const VALUE: [u8; 20] = *b"\0c\0c\0P\0r\0o\0f\0i\0l\0e\0r";
    let field = |off: u32, len: u32| t.get(off as usize..).and_then(|s| s.get(..len as usize)).ok_or_else(bad);
    for k in 0..count.min((t.len() - 16) / size) {
        let start = k.checked_mul(size).and_then(|v| v.checked_add(16)).ok_or_else(bad)?;
        let r = t.get(start..start + size).ok_or_else(bad)?;
        if be32(r, 4) != 18 || be32(r, 12) != 20 { continue; }
        if field(be32(r, 0), 18)? == NAME && field(be32(r, 8), 20)? == VALUE { return Ok(true); }
    }
    Ok(false)
}

type TagTable = Vec<([u8; 4], usize, usize)>;

fn tag_of<'a>(bytes: &'a [u8], tags: &TagTable, sig: &[u8; 4]) -> Option<&'a [u8]> {
    tags.iter().find(|t| &t.0 == sig).map(|&(_, o, l)| &bytes[o..o + l])
}

fn bad_structure(what: &str) -> Error { Error::NotIcc(format!("프로파일 구조가 올바르지 않습니다: {what}")) }

/// Calibrite 표본 셋이 모두 통과하는 검사만 둔다. 모든 접근은 태그 길이 안에서만 한다.
fn check_structure(bytes: &[u8], tags: &TagTable) -> Result<()> {
    let get = |sig: &[u8; 4]| tag_of(bytes, tags, sig).ok_or_else(|| bad_structure(&format!("{} 태그가 없습니다", String::from_utf8_lossy(sig))));
    for sig in [b"wtpt", b"chad", b"rXYZ", b"gXYZ", b"bXYZ", b"rTRC", b"gTRC", b"bTRC", b"meta"] { get(sig)?; }
    for sig in [b"rTRC", b"gTRC", b"bTRC"] {
        let t = get(sig)?;
        let name = String::from_utf8_lossy(sig);
        if t.len() < 12 || &t[..4] != b"para" { return Err(bad_structure(&format!("{name}이(가) para 형식이 아닙니다"))); }
        let func = u16::from_be_bytes([t[8], t[9]]) as usize;
        let Some(&n) = [1usize, 3, 4, 5, 7].get(func) else { return Err(bad_structure(&format!("{name} 함수 번호 {func}"))) };
        if t.len() < 12 + 4 * n { return Err(bad_structure(&format!("{name} 매개변수가 잘렸습니다"))); }
        if s15(t, 12) <= 0.0 { return Err(bad_structure(&format!("{name}의 g가 0 이하입니다"))); }   // s15Fixed16은 항상 유한하다
    }
    let mut sum = [0.0; 3];
    for sig in [b"rXYZ", b"gXYZ", b"bXYZ"] {
        let t = get(sig)?;
        if t.len() < 20 || &t[..4] != b"XYZ " { return Err(bad_structure("원색 태그가 XYZ 형식이 아닙니다")); }
        for k in 0..3 { sum[k] += s15(t, 8 + 4 * k); }
    }
    if (0..3).any(|k| (sum[k] - [0.9642, 1.0, 0.8249][k]).abs() > 2e-3) {
        return Err(bad_structure(&format!("원색 합 {:.4} {:.4} {:.4}이(가) D50과 다릅니다", sum[0], sum[1], sum[2])));
    }
    let w = get(b"wtpt")?;
    if w.len() < 20 || &w[..4] != b"XYZ " || s15(w, 12) <= 0.0 { return Err(bad_structure("wtpt")); }
    let c = get(b"chad")?;
    if c.len() < 44 || &c[..4] != b"sf32" { return Err(bad_structure("chad")); }
    if let Some(v) = tag_of(bytes, tags, b"vcgt") {
        let u16at = |o: usize| u16::from_be_bytes([v[o], v[o + 1]]) as usize;
        if v.len() < 18 || &v[..4] != b"vcgt" { return Err(bad_structure("vcgt")); }
        if be32(v, 8) == 0 {   // 표 형식만 본다 (식 형식은 단조 검사 대상이 아니다)
            let (ch, en, sz) = (u16at(12), u16at(14), u16at(16));
            if !(1..=2).contains(&sz) || ch.checked_mul(en).and_then(|n| n.checked_mul(sz)).is_none_or(|n| 18 + n > v.len()) {
                return Err(bad_structure("vcgt 표가 잘렸습니다"));
            }
            for c in 0..ch {
                let at = |k: usize| if sz == 2 { u16at(18 + 2 * (c * en + k)) } else { v[18 + c * en + k] as usize };
                if (1..en).any(|k| at(k) < at(k - 1)) { return Err(bad_structure("vcgt가 감소합니다")); }
            }
        }
    }
    Ok(())
}

impl MonitorProfile {
    pub fn open(path: &Path) -> Result<MonitorProfile> {
        let bytes = std::fs::read(path).map_err(|e| Error::Io(format!("{}: {e}", path.display())))?;
        MonitorProfile::from_bytes(bytes, path)
    }

    /// 바이트 검사를 모두 마친 뒤에야 lcms에 넘긴다.
    pub fn from_bytes(bytes: Vec<u8>, path: &Path) -> Result<MonitorProfile> {
        if bytes.len() < 132 || &bytes[36..40] != b"acsp" {
            return Err(Error::NotIcc("ICC 프로파일이 아닙니다".into()));
        }
        let n = be32(&bytes, 128) as usize;
        if n > (bytes.len() - 132) / 12 {
            return Err(Error::NotIcc("태그표가 파일보다 큽니다".into()));
        }
        let mut tags = Vec::with_capacity(n);
        for k in 0..n {
            let e = 132 + 12 * k;
            let (off, len) = (be32(&bytes, e + 4) as usize, be32(&bytes, e + 8) as usize);
            if off.checked_add(len).is_none_or(|end| end > bytes.len()) {
                return Err(Error::NotIcc("태그가 파일 범위를 넘습니다".into()));
            }
            tags.push(([bytes[e], bytes[e + 1], bytes[e + 2], bytes[e + 3]], off, len));
        }
        if &bytes[12..16] != b"mntr" {
            return Err(Error::NotMonitor(format!("모니터 프로파일이 아닙니다: 클래스 {}", String::from_utf8_lossy(&bytes[12..16]).trim())));
        }
        if &bytes[16..20] != b"RGB " {
            return Err(Error::NotRgb(format!("RGB 프로파일이 아닙니다: 색공간 {}", String::from_utf8_lossy(&bytes[16..20]).trim())));
        }
        let (major, minor) = (bytes[8], bytes[9] >> 4);
        if major != 4 {
            return Err(Error::Unsupported(format!("ICC v4만 받습니다 (이 파일은 v{major}.{minor})")));
        }
        if !is_calibrite(tag_of(&bytes, &tags, b"meta"))? {
            return Err(Error::Unsupported("Calibrite PROFILER가 만든 프로파일이 아닙니다 (meta 태그에 Calibrite=ccProfiler 없음)".into()));
        }
        check_structure(&bytes, &tags)?;
        let lcms = Profile::new_icc(&bytes).map_err(|e| Error::Lcms(e.to_string()))?;
        let p = MonitorProfile { path: path.to_path_buf(), bytes, lcms, tags };
        if let Tag::VcgtCurves(c) = p.lcms.read_tag(TagSignature::VcgtTag) {
            if c.iter().any(|t| t.estimated_entries().len() < 2) {
                return Err(Error::NotIcc("vcgt 표 항목이 2개 미만입니다".into()));
            }
        }
        Ok(p)
    }

    /// 파일 바이트 전체의 SHA-256.
    pub fn sha256(&self) -> [u8; 32] { crate::sha256::digest(&self.bytes) }

    pub fn version(&self) -> (u8, u8) { (self.bytes[8], self.bytes[9] >> 4) }

    pub fn tag_signatures(&self) -> Vec<String> {
        self.tags.iter().map(|t| String::from_utf8_lossy(&t.0).into_owned()).collect()
    }

    fn tag(&self, sig: &[u8; 4]) -> Option<&[u8]> {
        tag_of(&self.bytes, &self.tags, sig)
    }

    /// chad: sf32 아홉 개, 행 우선(타입 8바이트 뒤).
    fn chad(&self) -> Option<Mat3> {
        let t = self.tag(b"chad").filter(|t| t.len() >= 8 + 36)?;
        let mut m = [[0.0; 3]; 3];
        for k in 0..9 { m[k / 3][k % 3] = s15(t, 8 + 4 * k); }
        Some(m)
    }

    /// wtpt(XYZ 타입): X, Y, Z를 Y = 1로 정규화한다.
    fn wtpt(&self) -> Option<Vec3> {
        let t = self.tag(b"wtpt").filter(|t| t.len() >= 8 + 12)?;
        let y = s15(t, 12);
        Some([s15(t, 8) / y, 1.0, s15(t, 16) / y])
    }

    pub fn to_d50(&self) -> Mat3 {
        if let Some(c) = self.chad() { return c; }
        match self.wtpt() {
            Some(w) => bradford(w, D50_PCS),
            None => [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]],
        }
    }

    pub fn white_xyz(&self) -> Vec3 {
        if let Some(c) = self.chad() { return mul(&inverse(&c), D50_PCS); }
        self.wtpt().unwrap_or(D50_PCS)
    }

    pub fn vcgt(&self) -> Option<Vcgt> {
        match self.lcms.read_tag(TagSignature::VcgtTag) {
            Tag::VcgtCurves(c) => Some(Vcgt(c.map(|t| t.estimated_entries().iter().map(|&v| v as f64 / 65535.0).collect()))),
            _ => None,
        }
    }

    pub fn lcms(&self) -> &Profile { &self.lcms }
    pub fn path(&self) -> &Path { &self.path }
}
