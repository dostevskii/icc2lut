mod common; use common::*; use icc2lut::engine::Engine; use icc2lut::profile::MonitorProfile; use icc2lut::{build_lut, Options, WhiteMode}; use std::path::Path;
#[test] fn calibrite_relative_white_and_black() {
    let p = MonitorProfile::open(Path::new(SYNTH_A)).unwrap();
    let lut = build_lut(&p, &Options { vcgt: false, ..Options::default() }).unwrap();
    let n = lut.size; let w = lut.rgb[n * n * n - 1]; let b = lut.rgb[0];
    // D65 신호 흰색은 PCS D50이 된다. 이 프로파일의 원색 합은 고정소수 반올림만큼만 D50과 다르다.
    // 기대값은 태그 값으로 numpy에서 따로 풀어 구하고 1에서 자른 값이다.
    let e = [0.9999957500723837, 1.0, 1.0];
    for k in 0..3 { assert!((w[k] - e[k]).abs() < 1e-6, "{w:?}"); }
    assert!(b.iter().all(|c| c.abs() < 1e-6) && lut.lb < 1e-9);    // Calibrite: Lb = 0
}
#[test] fn lut_roundtrip_is_the_profile() {                    // 설계서 9장 2번 (합격의 중심)
    for path in [SYNTH_A, SYNTH_B] {
        let p = MonitorProfile::open(Path::new(path)).unwrap();
        let lut = build_lut(&p, &Options { vcgt: false, ..Options::default() }).unwrap();
        let e = Engine::new(&p).unwrap();
        let back = e.forward(&lut.rgb);
        let target = targets_relative(&p, 33);
        let inside: Vec<_> = target.iter().zip(&back).zip(&lut.rgb)
            .filter(|(_, rgb)| rgb.iter().all(|c| *c > 0.0 && *c < 1.0))   // 색역 안 점만
            .map(|((t, b), _)| delta_e2000(*t, *b)).collect();
        assert!(inside.len() * 10 >= 33 * 33 * 33 * 9, "{path}: 비교한 점이 너무 적다: {}", inside.len());
        let worst = inside.iter().cloned().fold(0.0, f64::max);
        assert!(worst <= 0.05, "{path}: {worst}");
    }
}
#[test] fn vcgt_is_applied_last() {
    let p = MonitorProfile::open(Path::new(SYNTH_A)).unwrap();
    let a = build_lut(&p, &Options { vcgt: false, ..Options::default() }).unwrap();
    let b = build_lut(&p, &Options::default()).unwrap();
    let v = p.vcgt().unwrap();
    for (x, y) in a.rgb.iter().zip(&b.rgb) { assert_eq!(v.apply(*x), *y); }
    assert!(b.vcgt_applied);
}
#[test] fn no_vcgt_profile_builds_without_curves() {             // Review Focus 3
    let p = MonitorProfile::open(&calibrite_without_vcgt()).unwrap();
    assert!(!build_lut(&p, &Options::default()).unwrap().vcgt_applied);
}
fn absolute_white_is_d65_and_fits_for(path: &str) {
    let p = MonitorProfile::open(Path::new(path)).unwrap();
    let lut = build_lut(&p, &Options { vcgt: false, white: WhiteMode::Absolute, ..Options::default() }).unwrap();
    let n = lut.size; let w = lut.rgb[n * n * n - 1];
    assert!((w.iter().cloned().fold(0.0, f64::max) - 1.0).abs() < 1e-6);
    let e = Engine::new(&p).unwrap();
    let x = icc2lut::color::mul(&icc2lut::color::inverse(&p.to_d50()), e.forward(&[w])[0]);
    let s = x[0] + x[1] + x[2];
    assert!((x[0] / s - 0.3127).abs() < 1e-4 && (x[1] / s - 0.3290).abs() < 1e-4);
}
#[test] fn absolute_white_is_d65_and_fits() { absolute_white_is_d65_and_fits_for(SYNTH_A); }
#[test] fn absolute_white_on_synthetic_b() { absolute_white_is_d65_and_fits_for(SYNTH_B); }
#[test] fn bad_size_rejected() {
    let p = MonitorProfile::open(Path::new(SYNTH_A)).unwrap();
    assert!(matches!(build_lut(&p, &Options { size: 2, ..Options::default() }), Err(icc2lut::Error::BadOption(_))));
}

/// 폴더 아래 `.icc`를 모두 모은다(하위 폴더 포함).
fn icc_files(dir: &Path, out: &mut Vec<std::path::PathBuf>) {
    for e in std::fs::read_dir(dir).into_iter().flatten().flatten() {
        let p = e.path();
        if p.is_dir() { icc_files(&p, out) } else if p.extension().is_some_and(|x| x.eq_ignore_ascii_case("icc")) { out.push(p) }
    }
}
#[test] #[ignore] fn all_calibrite_profiles_roundtrip() {      // 설계서 9장 2번, M3 (개정 1). cargo test --release -- --ignored all_calibrite_profiles_roundtrip --nocapture
    let mut files = Vec::new();
    icc_files(&Path::new(env!("CARGO_MANIFEST_DIR")).join("testdata"), &mut files);
    let local = std::env::var_os("LOCALAPPDATA").expect("LOCALAPPDATA");
    icc_files(&Path::new(&local).join("Calibrite").join("calibrite PROFILER"), &mut files);
    assert!(files.len() >= 3, "프로파일을 너무 적게 찾았다: {files:?}");
    for path in files {
        let p = MonitorProfile::open(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
        let lut = build_lut(&p, &Options { vcgt: false, ..Options::default() }).unwrap();
        let back = Engine::new(&p).unwrap().forward(&lut.rgb);
        let target = targets_relative(&p, 33);
        let inside: Vec<_> = target.iter().zip(&back).zip(&lut.rgb)
            .filter(|(_, rgb)| rgb.iter().all(|c| *c > 0.0 && *c < 1.0))
            .map(|((t, b), _)| delta_e2000(*t, *b)).collect();
        assert!(inside.len() * 10 >= 33 * 33 * 33 * 9, "{}: 비교한 점이 너무 적다: {}", path.display(), inside.len());
        let worst = inside.iter().cloned().fold(0.0, f64::max);
        println!("{} | worst dE2000 {:.3e} | compared {} | out_of_gamut {} | not_converged {}", path.display(), worst, inside.len(), lut.clipped, lut.not_converged);
        assert!(worst <= 0.05, "{}: {worst}", path.display());
    }
}
