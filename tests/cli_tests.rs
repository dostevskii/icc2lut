mod common;
use common::*;
use icc2lut::{cube::write_cube, Lut};
use std::path::PathBuf;
use std::process::{Command, Output};

fn fresh_dir(tag: &str) -> PathBuf {
    static SEQ: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    let d = std::env::temp_dir().join(format!("icc2lut_cli_{tag}_{}_{}", std::process::id(), SEQ.fetch_add(1, std::sync::atomic::Ordering::Relaxed)));
    std::fs::create_dir_all(&d).unwrap();
    d
}
/// Calibrite 저장 폴더로 입력(첫 인자)이 있는 폴더를 준다. 디버그 빌드의 시험용 변수.
fn run(dir: &PathBuf, args: &[&str]) -> Output {
    let parent = std::path::Path::new(args.first().copied().unwrap_or("")).parent().unwrap_or(std::path::Path::new("")).to_path_buf();
    run_saved(dir, args, &parent)
}
fn run_saved(dir: &PathBuf, args: &[&str], saved: &std::path::Path) -> Output {
    Command::new(env!("CARGO_BIN_EXE_icc2lut")).args(args).current_dir(dir).env("ICC2LUT_TEST_CALIBRITE_DIR", saved).output().unwrap()
}
fn test_lut() -> Lut {
    Lut { size: 2, rgb: vec![], lb: 0.0, clipped: 0, not_converged: 0, vcgt_applied: false, abs_scale: None }
}

#[test] fn default_run_writes_valid_cube() {
    let d = fresh_dir("default"); let out = run(&d, &[SYNTH_A]);
    assert!(out.status.success());
    let f = d.join("synthetic_a_Rec709_BT1886_33.cube");
    let bytes = std::fs::read(&f).unwrap();
    assert!(!bytes.contains(&b'\r'));
    assert!(bytes.iter().all(|b| *b == b'\n' || *b == b'\t' || (0x20..=0x7e).contains(b)));
    let text = String::from_utf8(bytes).unwrap();
    assert!(text.lines().all(|l| l.len() <= 250));
    let data: Vec<&str> = text.lines().filter(|l| !l.starts_with('#') && !l.starts_with("LUT_") && !l.starts_with("DOMAIN_")).collect();
    assert_eq!(data.len(), 33 * 33 * 33);
    assert!(text.contains("LUT_3D_SIZE 33\n"));
}
#[test] fn red_changes_fastest() {
    let lut = Lut { size: 2, rgb: vec![[0.,0.,0.],[1.,0.,0.],[0.,1.,0.],[1.,1.,0.],[0.,0.,1.],[1.,0.,1.],[0.,1.,1.],[1.,1.,1.]], ..test_lut() };
    let p = write_temp("red_fastest.cube", b"");
    write_cube(&p, &lut, &["x".to_string()]).unwrap();
    let text = std::fs::read_to_string(&p).unwrap();
    let data: Vec<&str> = text.lines().filter(|l| !l.starts_with('#') && !l.starts_with("LUT_") && !l.starts_with("DOMAIN_")).collect();
    assert_eq!(data[1], "1.000000 0.000000 0.000000");
    assert_eq!(data[2], "0.000000 1.000000 0.000000");
}
#[test] fn non_ascii_path_comment_is_sanitized() {
    let d = fresh_dir("sup"); let p = calibrite_in_non_ascii_dir();
    assert!(run(&d, &[p.to_str().unwrap()]).status.success());
    let bytes = std::fs::read(d.join("synthetic_a_Rec709_BT1886_33.cube")).unwrap();
    assert!(bytes.iter().all(|b| *b == b'\n' || (0x20..=0x7e).contains(b)));
}
fn stderr_of(o: &Output) -> String { String::from_utf8_lossy(&o.stderr).into_owned() }
#[test] fn v2_profile_exit_1() {
    let o = run(&fresh_dir("v2"), &[SRGB_NO_VCGT]); let e = stderr_of(&o);
    assert_eq!(o.status.code(), Some(1));
    assert!(e.contains("v4") && !e.contains("읽을 수 없습니다"), "{e}");
}
#[test] fn printer_profile_exit_1() {
    let o = run(&fresh_dir("prn"), &[PRINTER_CMYK]); let e = stderr_of(&o);
    assert_eq!(o.status.code(), Some(1));
    assert!(e.contains("모니터 프로파일이 아닙니다") && !e.contains("읽을 수 없습니다"), "{e}");
}
#[test] fn output_without_file_name_is_bad_option() {
    for o in ["", ".."] {
        let out = run(&fresh_dir("noname"), &[SYNTH_A, "-o", o]); let e = stderr_of(&out);
        assert_eq!(out.status.code(), Some(1), "{o:?}");
        assert!(e.contains("잘못된 옵션입니다") && !e.contains("panicked"), "{o:?}: {e}");
    }
}
#[test] fn output_may_not_be_input_or_non_cube() {
    let d = fresh_dir("selfout"); let icc = d.join("synthetic_a.icc");
    std::fs::copy(SYNTH_A, &icc).unwrap();
    let before = std::fs::read(&icc).unwrap();
    for target in [icc.to_str().unwrap(), "synthetic_a.icc", "out.txt", "out"] {
        let o = run(&d, &[icc.to_str().unwrap(), "-o", target, "--force"]);
        assert_eq!(o.status.code(), Some(1), "{target}");
        assert!(stderr_of(&o).contains("-o "), "{target}");
        assert_eq!(std::fs::read(&icc).unwrap(), before, "{target}");
    }
    assert!(!d.join("out.txt").exists() && !d.join("out").exists());
    assert!(run(&d, &[icc.to_str().unwrap(), "-o", "OK.CUBE"]).status.success());
}
#[test] fn write_failure_names_path_and_is_not_a_read_error() {
    let d = fresh_dir("wfail");
    let o = run(&d, &[SYNTH_A, "-o", "no_such_dir/x.cube"]); let e = stderr_of(&o);
    assert_eq!(o.status.code(), Some(1));
    assert!(e.starts_with("파일을 쓸 수 없습니다: ") && e.contains("no_such_dir") && !e.contains("읽을 수 없습니다") && e.trim_end().lines().count() == 1, "{e}");
}
#[test] fn resolve_copy_failure_keeps_local_cube_and_says_so() {
    let d = fresh_dir("rfail"); let blocker = fresh_dir("rblock").join("file");
    std::fs::write(&blocker, b"x").unwrap();   // 이 파일 아래에는 폴더를 만들 수 없다
    let o = Command::new(env!("CARGO_BIN_EXE_icc2lut")).args([SYNTH_A, "--resolve"]).current_dir(&d)
        .env("ICC2LUT_TEST_CALIBRITE_DIR", testdata()).env("ICC2LUT_TEST_RESOLVE_DIR", blocker.join("sub")).output().unwrap();
    let e = stderr_of(&o);
    assert_eq!(o.status.code(), Some(1));
    assert!(e.starts_with("파일을 쓸 수 없습니다: ") && e.contains("Resolve") && e.contains("로컬 .cube는 남겨 두었습니다") && !e.contains("읽을 수 없습니다") && e.trim_end().lines().count() == 1, "{e}");
    assert!(d.join("synthetic_a_Rec709_BT1886_33.cube").exists());
}
#[test] fn options_line_has_k_only_for_absolute_white() {
    let line = |args: &[&str]| {
        let d = fresh_dir("optk"); let mut a = vec![SYNTH_A, "--size", "17"]; a.extend_from_slice(args);
        assert!(run_saved(&d, &a, &testdata()).status.success());
        let f = std::fs::read_dir(&d).unwrap().next().unwrap().unwrap().path();
        std::fs::read_to_string(f).unwrap().lines().find(|l| l.starts_with("# Options:")).unwrap().to_string()
    };
    assert_eq!(line(&[]), "# Options: size=17 trc=Bt1886 white=Relative vcgt=true");
    let l = line(&["--white", "absolute"]);
    assert!(l.starts_with("# Options: size=17 trc=Bt1886 white=Absolute vcgt=true k=0.99097"), "{l}");
    assert_eq!(l.rsplit("k=").next().unwrap().split('.').nth(1).unwrap().len(), 9, "{l}");
}
const NOTICE: &str = "보정 곡선(vcgt) 없음: 곡선 없이 만들었습니다";
#[test] fn no_vcgt_notice() {
    let p = calibrite_without_vcgt();
    let o = run(&fresh_dir("novcgt"), &[p.to_str().unwrap()]);
    assert!(o.status.success());
    assert!(String::from_utf8_lossy(&o.stdout).contains(NOTICE));
    let o = run(&fresh_dir("flagnovcgt"), &[SYNTH_A, "--no-vcgt"]);
    assert!(o.status.success());
    assert!(!String::from_utf8_lossy(&o.stdout).contains(NOTICE));
}
#[test] fn resolve_refuses_overwrite_without_force() {
    let d = fresh_dir("res"); let r = fresh_dir("resdest");
    let run_r = |extra: &[&str]| {
        let mut args = vec![SYNTH_A, "--resolve"]; args.extend_from_slice(extra);
        Command::new(env!("CARGO_BIN_EXE_icc2lut")).args(&args).current_dir(&d).env("ICC2LUT_TEST_CALIBRITE_DIR", std::path::Path::new(SYNTH_A).parent().unwrap()).env("ICC2LUT_TEST_RESOLVE_DIR", &r).output().unwrap()
    };
    let name = "synthetic_a_Rec709_BT1886_33.cube";
    std::fs::write(r.join(name), b"old").unwrap();
    let o = run_r(&[]);
    assert_eq!(o.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&o.stderr).contains(name));
    assert!(!d.join(name).exists());
    assert_eq!(std::fs::read(r.join(name)).unwrap(), b"old");
    assert!(run_r(&["--force"]).status.success());
    assert!(std::fs::metadata(r.join(name)).unwrap().len() > 3);
}
#[test] fn refuses_overwrite_without_force() {
    let d = fresh_dir("ow"); assert!(run(&d, &[SYNTH_A]).status.success());
    assert_eq!(run(&d, &[SYNTH_A]).status.code(), Some(1));
    assert!(run(&d, &[SYNTH_A, "--force"]).status.success());
}
#[test] fn bad_options_exit_1() {
    for args in [vec![SYNTH_A, "--size", "2"], vec![SYNTH_A, "--size", "abc"], vec![SYNTH_A, "--bogus"], vec![], vec![SYNTH_A, "--gamma", "2.2"]] {
        assert_eq!(run(&fresh_dir("bad"), &args).status.code(), Some(1), "{args:?}");
    }
}
#[test] fn version_flag_prints_package_version() {
    let o = run(&fresh_dir("version"), &["--version"]);
    assert!(o.status.success());
    assert_eq!(String::from_utf8_lossy(&o.stdout).trim_end(), concat!("icc2lut ", env!("CARGO_PKG_VERSION")));
}
#[test] fn info_shows_version() { let o = run(&fresh_dir("info"), &[SYNTH_A, "--info"]); assert!(String::from_utf8_lossy(&o.stdout).contains("4.4")); }
#[test] fn option_names_in_file_name() {
    let d = fresh_dir("names");
    assert!(run(&d, &[SYNTH_A, "--trc", "gamma", "--gamma", "2.2", "--white", "absolute", "--no-vcgt", "--size", "17"]).status.success());
    assert!(d.join("synthetic_a_Rec709_Gamma2.2_AbsD65_NoVcgt_17.cube").exists());
}

fn testdata() -> std::path::PathBuf { std::path::Path::new(SYNTH_A).parent().unwrap().to_path_buf() }
#[test] fn unsaved_profile_stops() {
    let d = fresh_dir("unsaved"); let other = fresh_dir("othersaved");
    let mut b = std::fs::read(SYNTH_A).unwrap(); let n = b.len(); b[n - 1] ^= 1;   // 끝 바이트(저작권 글)만 바꾼다
    std::fs::write(other.join("synthetic_a.icc"), &b).unwrap();
    let o = run_saved(&d, &[SYNTH_A], &other);
    assert_eq!(o.status.code(), Some(1));
    assert!(std::fs::read_dir(&d).unwrap().next().is_none(), "출력 파일이 생기면 안 됩니다");
    assert!(String::from_utf8_lossy(&o.stderr).contains("synthetic_a.icc"));
}
#[test] fn cube_records_input_hash_and_saved_name() {
    let d = fresh_dir("hash");
    assert!(run_saved(&d, &[SYNTH_A], &testdata()).status.success());
    let text = std::fs::read_to_string(d.join("synthetic_a_Rec709_BT1886_33.cube")).unwrap();
    let hex = icc2lut::sha256::hex(&icc2lut::sha256::digest(&std::fs::read(SYNTH_A).unwrap()));
    assert!(text.lines().any(|l| l == format!("# input sha256 {hex}")));
    let l = text.lines().find(|l| l.starts_with("# calibrite saved ")).unwrap();
    assert!(l.ends_with("/synthetic_a.icc") && !l.contains('\\'), "{l}");
}
#[test] fn info_shows_hash_without_stopping() {
    let other = fresh_dir("infoother");
    let o = run_saved(&fresh_dir("infohash"), &[SYNTH_A, "--info"], &other);
    assert_eq!(o.status.code(), Some(0));
    let t = String::from_utf8_lossy(&o.stdout);
    let hex = icc2lut::sha256::hex(&icc2lut::sha256::digest(&std::fs::read(SYNTH_A).unwrap()));
    assert!(t.contains(&hex) && t.contains("Calibrite 저장본과 다름"), "{t}");
    let o = run_saved(&fresh_dir("infosame"), &[SYNTH_A, "--info"], &testdata());
    assert!(String::from_utf8_lossy(&o.stdout).contains("Calibrite 저장본과 같음: "));
}

#[test] fn cube_header_has_no_full_path() {
    let d = fresh_dir("nopath");
    let abs = std::fs::canonicalize(SYNTH_A).unwrap();
    assert!(abs.is_absolute());
    assert!(run_saved(&d, &[abs.to_str().unwrap()], &testdata()).status.success());
    let text = std::fs::read_to_string(d.join("synthetic_a_Rec709_BT1886_33.cube")).unwrap();
    assert!(text.lines().any(|l| l == "# Input profile: synthetic_a.icc"));
    for l in text.lines().filter(|l| l.starts_with('#')) {
        let body = l.strip_prefix("# calibrite saved ").map(|r| { assert_eq!(r.matches('/').count(), 1, "{l}"); r.replacen('/', "", 1) });
        let body = body.as_deref().unwrap_or(l);
        assert!(!body.contains(['\\', '/']) && !body.contains(":\\") && !body.contains(":/"), "경로가 들어 있습니다: {l}");
    }
}
