use icc2lut::engine::Engine;
use icc2lut::profile::MonitorProfile;
use icc2lut::saved::{self, Saved};
use icc2lut::sha256;
use icc2lut::transfer::Trc;
use icc2lut::{build_lut, cube, Error, Options, WhiteMode};
use std::path::PathBuf;
use std::time::{Instant, SystemTime, UNIX_EPOCH};

const USAGE: &str = "사용법: icc2lut <프로파일.icc|icm> [-o 파일] [--size 17|33|65] [--trc bt1886|gamma] [--gamma g] [--white relative|absolute] [--no-vcgt] [--force] [--resolve] [--info] [--version]";
const RESOLVE_DIR: &str = r"C:\ProgramData\Blackmagic Design\DaVinci Resolve\Support\LUT\icc2lut";

struct Args {
    input: PathBuf,
    output: Option<PathBuf>,
    opts: Options,
    force: bool,
    resolve: bool,
    info: bool,
}

fn bad<T>(s: impl Into<String>) -> Result<T, Error> { Err(Error::BadOption(s.into())) }

fn parse(argv: Vec<String>) -> Result<Args, Error> {
    let mut a = Args { input: PathBuf::new(), output: None, opts: Options::default(), force: false, resolve: false, info: false };
    let (mut input, mut gamma, mut gamma_trc) = (None, None, false);
    let mut it = argv.into_iter();
    while let Some(s) = it.next() {
        let mut val = |name: &str| it.next().ok_or_else(|| Error::BadOption(format!("{name} 값이 없습니다")));
        match s.as_str() {
            "-o" | "--output" => a.output = Some(PathBuf::from(val(&s)?)),
            "--size" => { let v = val(&s)?; a.opts.size = v.parse().or_else(|_| bad(format!("--size {v}")))? }
            "--trc" => match val(&s)?.as_str() { "bt1886" => gamma_trc = false, "gamma" => gamma_trc = true, v => return bad(format!("--trc {v}")) },
            "--gamma" => { let v = val(&s)?; gamma = Some(v.parse::<f64>().ok().filter(|g| g.is_finite() && *g > 0.0).map_or_else(|| bad(format!("--gamma {v}")), Ok)?) }
            "--white" => match val(&s)?.as_str() { "relative" => a.opts.white = WhiteMode::Relative, "absolute" => a.opts.white = WhiteMode::Absolute, v => return bad(format!("--white {v}")) },
            "--no-vcgt" => a.opts.vcgt = false,
            "--force" => a.force = true,
            "--resolve" => a.resolve = true,
            "--info" => a.info = true,
            f if f.starts_with('-') => return bad(f.to_string()),
            _ if input.is_none() => input = Some(PathBuf::from(&s)),
            _ => return bad(format!("프로파일이 둘 이상입니다: {s}")),
        }
    }
    a.input = input.ok_or_else(|| Error::BadOption("프로파일 경로가 없습니다".into()))?;
    if gamma.is_some() && !gamma_trc { return bad("--gamma는 --trc gamma일 때만 쓸 수 있습니다"); }
    if gamma_trc { a.opts.trc = Trc::Gamma(gamma.unwrap_or(2.4)); }
    Ok(a)
}

fn out_name(a: &Args) -> String {
    let stem = a.input.file_stem().map_or_else(String::new, |s| s.to_string_lossy().into_owned());
    let trc = match a.opts.trc { Trc::Bt1886 => "BT1886".to_string(), Trc::Gamma(g) => format!("Gamma{g}") };
    let abs = if a.opts.white == WhiteMode::Absolute { "_AbsD65" } else { "" };
    let nov = if a.opts.vcgt { "" } else { "_NoVcgt" };
    format!("{stem}_Rec709_{trc}{abs}{nov}_{}.cube", a.opts.size)
}

/// 만든 시각(UTC), 외부 crate 없이 날짜 계산.
fn utc_now() -> String {
    let t = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs());
    let (days, rem) = ((t / 86400) as i64, t % 86400);
    let z = days + 719468;
    let era = z.div_euclid(146097);
    let doe = z.rem_euclid(146097);
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + (m <= 2) as i64;
    format!("{y:04}-{m:02}-{d:02} {:02}:{:02}:{:02} UTC", rem / 3600, rem / 60 % 60, rem % 60)
}

/// 디버그 빌드에서만 시험용 환경 변수로 Resolve 폴더를 바꿀 수 있다.
fn resolve_dir() -> PathBuf {
    if cfg!(debug_assertions) {
        if let Some(d) = std::env::var_os("ICC2LUT_TEST_RESOLVE_DIR") { return PathBuf::from(d); }
    }
    PathBuf::from(RESOLVE_DIR)
}

fn wr(path: &std::path::Path, e: impl std::fmt::Display) -> Error { Error::Write(format!("{}: {e}", path.display())) }

/// 입력이 Calibrite PROFILER가 저장한 같은 이름의 파일과 바이트까지 같은지 본다.
fn saved_for(p: &MonitorProfile) -> Result<Saved, Error> {
    let name = p.path().file_name().map_or_else(String::new, |n| n.to_string_lossy().into_owned());
    saved::check(&p.sha256(), &name, &saved::calibrite_dirs())
}
fn saved_label(s: &Saved) -> String {
    format!("{}/{}", s.version, s.path.file_name().map_or_else(String::new, |n| n.to_string_lossy().into_owned()))
}

fn info(p: &MonitorProfile) -> Result<(), Error> {
    let (maj, min) = p.version();
    let w = p.white_xyz();
    let s = w[0] + w[1] + w[2];
    let (b, wy) = Engine::new(p)?.black_white_y();
    println!("판: {maj}.{min}");
    println!("태그: {}", p.tag_signatures().join(" "));
    println!("흰색 xy: {:.4} {:.4}", w[0] / s, w[1] / s);
    println!("lb: {:.6}", b / wy);
    println!("vcgt: {}", if p.vcgt().is_some() { "있음" } else { "없음" });
    println!("sha256: {}", sha256::hex(&p.sha256()));
    match saved_for(p) {
        Ok(s) => println!("Calibrite 저장본과 같음: {}", saved_label(&s)),
        Err(Error::NotSaved(m)) => println!("Calibrite 저장본과 다름: {m}"),
        Err(e) => return Err(e),
    }
    Ok(())
}

fn run() -> Result<(), Error> {
    let argv: Vec<String> = std::env::args().skip(1).collect();
    if argv == ["--version"] { println!("icc2lut {}", env!("CARGO_PKG_VERSION")); return Ok(()); }
    let a = parse(argv)?;
    let p = MonitorProfile::open(&a.input)?;
    if a.info { return info(&p); }
    let out = a.output.clone().unwrap_or_else(|| PathBuf::from(out_name(&a)));
    let Some(file_name) = out.file_name() else { return bad(format!("-o {}: 파일 이름이 없습니다", out.display())) };
    if !out.extension().is_some_and(|x| x.eq_ignore_ascii_case("cube")) {
        return bad(format!("-o {}: 출력 파일 확장자는 .cube여야 합니다", out.display()));
    }
    if let (Ok(i), Ok(o)) = (std::fs::canonicalize(&a.input), std::fs::canonicalize(&out)) {
        if i == o { return bad(format!("-o {}: 입력 프로파일과 같은 파일입니다", out.display())); }
    }
    if out.exists() && !a.force {
        return Err(wr(&out, "이미 있습니다. 덮어쓰려면 --force를 주십시오"));
    }
    let resolve_dest = resolve_dir().join(file_name);
    if a.resolve && resolve_dest.exists() && !a.force {
        return Err(wr(&resolve_dest, "Resolve 폴더에 이미 있습니다. 덮어쓰려면 --force를 주십시오"));
    }
    let saved = saved_for(&p)?;
    let t0 = Instant::now();
    let lut = build_lut(&p, &a.opts)?;
    let o = &a.opts;
    let comments = vec![
        format!("Made by icc2lut {}", env!("CARGO_PKG_VERSION")),
        format!("Input profile: {}", a.input.file_name().map_or_else(String::new, |n| n.to_string_lossy().into_owned())),
        format!("Options: size={} trc={:?} white={:?} vcgt={}{}", o.size, o.trc, o.white, o.vcgt,
            lut.abs_scale.map_or_else(String::new, |k| format!(" k={k:.9}"))),
        format!("lb={:.6} out_of_gamut={} not_converged={}", lut.lb, lut.clipped, lut.not_converged),
        format!("input sha256 {}", sha256::hex(&p.sha256())),
        format!("calibrite saved {}", saved_label(&saved)),
        format!("Created: {}", utc_now()),
    ];
    cube::write_cube(&out, &lut, &comments).map_err(|e| wr(&out, e))?;
    print!("{} ({:.1}초) lb={:.6} 색역 밖 {}점, 수렴 안 됨 {}점, vcgt {}",
        out.display(), t0.elapsed().as_secs_f64(), lut.lb, lut.clipped, lut.not_converged,
        if lut.vcgt_applied { "적용" } else { "미적용" });
    if o.vcgt && !lut.vcgt_applied { print!(" - 보정 곡선(vcgt) 없음: 곡선 없이 만들었습니다"); }
    println!();
    if a.resolve {
        let dir = resolve_dest.parent().unwrap();
        let kept = |e: std::io::Error| wr(&resolve_dest, format!("Resolve 폴더 복사에 실패했습니다 (로컬 .cube는 남겨 두었습니다: {}): {e}", out.display()));
        std::fs::create_dir_all(dir).map_err(kept)?;
        std::fs::copy(&out, &resolve_dest).map_err(kept)?;
        println!("Resolve 폴더에 복사했습니다: {}", dir.display());
    }
    Ok(())
}

fn main() {
    if let Err(e) = run() {
        eprintln!("{e}");
        if matches!(e, Error::BadOption(_)) { eprintln!("{USAGE}"); }
        std::process::exit(1);
    }
}
