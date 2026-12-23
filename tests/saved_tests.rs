mod common; use common::*;
use icc2lut::saved::{calibrite_dirs, check};
use icc2lut::{sha256, Error};
use std::path::PathBuf;

fn hash(path: &str) -> [u8; 32] { sha256::digest(&std::fs::read(path).unwrap()) }
fn dir_with(tag: &str, name: &str, bytes: &[u8]) -> PathBuf {
    let d = std::env::temp_dir().join(format!("icc2lut_saved_{}_{tag}", std::process::id()));
    std::fs::create_dir_all(&d).unwrap();
    std::fs::write(d.join(name), bytes).unwrap();
    d
}
const NAME: &str = "synthetic_a.icc";

#[test] fn saved_matches_same_file() {
    let d = dir_with("same", NAME, &std::fs::read(SYNTH_A).unwrap());
    let s = check(&hash(SYNTH_A), NAME, &[d.clone()]).unwrap();
    assert_eq!(s.path, d.join(NAME));
}
#[test] fn saved_rejects_changed_bytes() {
    let mut b = std::fs::read(SYNTH_A).unwrap(); b[1000] ^= 1;
    let d = dir_with("changed", NAME, &b);
    assert!(matches!(check(&hash(SYNTH_A), NAME, &[d]), Err(Error::NotSaved(m)) if m.contains(NAME)));
}
#[test] fn saved_rejects_missing_name() {
    let d = dir_with("missing", "other.icc", &std::fs::read(SYNTH_A).unwrap());
    assert!(matches!(check(&hash(SYNTH_A), NAME, &[d]), Err(Error::NotSaved(m)) if m.contains(NAME)));
}
#[test] fn saved_rejects_no_folders() {
    assert!(matches!(check(&hash(SYNTH_A), NAME, &[]), Err(Error::NotSaved(_))));
}
#[test] #[ignore = "이 PC의 Calibrite 설치에 기댄다"]
fn real_calibrite_profiles_match_themselves() {
    let dirs = calibrite_dirs();
    let files: Vec<PathBuf> = dirs.iter().flat_map(|d| std::fs::read_dir(d).unwrap().flatten().map(|e| e.path()))
        .filter(|p| p.extension().is_some_and(|x| x == "icc")).collect();
    assert!(!files.is_empty(), "{dirs:?}");
    for p in files {
        let name = p.file_name().unwrap().to_string_lossy().into_owned();
        let s = check(&hash(p.to_str().unwrap()), &name, &dirs).unwrap();
        println!("{}/{name}", s.version);
    }
}
