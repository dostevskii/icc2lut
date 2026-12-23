//! 입력이 Calibrite PROFILER가 저장한 같은 이름의 파일과 바이트까지 같은지 SHA-256으로 본다.
use crate::{sha256, Error, Result};
use std::path::{Path, PathBuf};

#[derive(Clone, Debug)]
pub struct Saved {
    pub version: String,
    pub path: PathBuf,
}

/// `%LOCALAPPDATA%\Calibrite\calibrite PROFILER\*\profiles` 중 있는 폴더 전부.
/// 디버그 빌드에서만 ICC2LUT_TEST_CALIBRITE_DIR가 그 폴더 하나로 대신한다. 릴리스 빌드는 읽지 않는다.
pub fn calibrite_dirs() -> Vec<PathBuf> {
    if cfg!(debug_assertions) {
        if let Some(d) = std::env::var_os("ICC2LUT_TEST_CALIBRITE_DIR") { return vec![PathBuf::from(d)]; }
    }
    let Some(base) = std::env::var_os("LOCALAPPDATA") else { return vec![] };
    let root = Path::new(&base).join("Calibrite").join("calibrite PROFILER");
    let mut dirs: Vec<PathBuf> = std::fs::read_dir(root).into_iter().flatten().flatten()
        .map(|e| e.path().join("profiles")).filter(|p| p.is_dir()).collect();
    dirs.sort();
    dirs
}

/// 판 이름: `<판>\profiles`면 <판>, 아니면 폴더 이름.
fn version_of(dir: &Path) -> String {
    let d = if dir.file_name().is_some_and(|n| n == "profiles") { dir.parent().unwrap_or(dir) } else { dir };
    d.file_name().map_or_else(|| "?".into(), |n| n.to_string_lossy().into_owned())
}

/// 같은 이름·같은 해시의 저장본을 돌려준다. 없으면 NotSaved(입력 이름과 살펴본 판).
pub fn check(input: &[u8; 32], input_name: &str, dirs: &[PathBuf]) -> Result<Saved> {
    let mut seen = Vec::new();
    for d in dirs {
        let (version, path) = (version_of(d), d.join(input_name));
        seen.push(match std::fs::read(&path) {
            Ok(b) if &sha256::digest(&b) == input => return Ok(Saved { version, path }),
            Ok(_) => format!("{version}(내용이 다름)"),
            Err(_) => format!("{version}(같은 이름 없음)"),
        });
    }
    let looked = if seen.is_empty() { "Calibrite 저장 폴더를 찾지 못했습니다".to_string() } else { format!("살펴본 판: {}", seen.join(", ")) };
    Err(Error::NotSaved(format!("입력 {input_name}: {looked}")))
}
