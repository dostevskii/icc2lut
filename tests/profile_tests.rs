mod common; use common::*; use icc2lut::profile::MonitorProfile; use std::path::Path;
#[test] fn calibrite_v4_header_and_tags() {
    let p = MonitorProfile::open(Path::new(SYNTH_A)).unwrap();
    assert_eq!(p.version(), (4, 4));
    for t in ["chad", "wtpt", "rXYZ", "rTRC", "vcgt", "lumi"] { assert!(p.tag_signatures().iter().any(|s| s == t), "{t}"); }
}
#[test] fn calibrite_chad_and_white() {
    let p = MonitorProfile::open(Path::new(SYNTH_A)).unwrap();
    let c = p.to_d50();
    let e = [1.0479, 0.02135, -0.05893, 0.02615, 0.99765, -0.01959, -0.01149, 0.01915, 0.69859];
    for k in 0..9 { assert!((c[k / 3][k % 3] - e[k]).abs() < 1e-4); }
    let w = p.white_xyz(); let s = w[0] + w[1] + w[2];
    assert!((w[0] / s - 0.308).abs() < 1e-3 && (w[1] / s - 0.319).abs() < 1e-3);   // 설계서 4장 3번
}
#[test] fn srgb_v2_rejected() {
    assert!(matches!(MonitorProfile::open(Path::new(SRGB_NO_VCGT)), Err(icc2lut::Error::Unsupported(m)) if m.contains("v2")));
}
#[test] fn synthetic_b_accepted() {
    let p = MonitorProfile::open(Path::new(SYNTH_B)).unwrap();
    assert_eq!(p.version(), (4, 4)); assert!(p.vcgt().is_some());
}
#[test] fn non_calibrite_v4_rejected() {
    let mut b = std::fs::read(SYNTH_A).unwrap();
    let (_, off, _) = find_tag(&b, b"meta");
    let name_off = u32::from_be_bytes(b[off + 16..off + 20].try_into().unwrap()) as usize;
    assert_eq!(&b[off + name_off..off + name_off + 2], &[0, b'C']);
    b[off + name_off + 1] = b'X';
    let r = MonitorProfile::open(&write_temp("icc2lut_not_calibrite.icc", &b));
    assert!(matches!(r, Err(icc2lut::Error::Unsupported(m)) if m.contains("Calibrite")));
}
#[test] fn malformed_meta_is_rejected_not_panicking() {
    let mut b = std::fs::read(SYNTH_A).unwrap();
    let (_, off, _) = find_tag(&b, b"meta");
    b[off + 16..off + 20].copy_from_slice(&u32::MAX.to_be_bytes());   // 이름 오프셋이 범위 밖
    let r = MonitorProfile::open(&write_temp("icc2lut_bad_meta.icc", &b));
    assert!(matches!(r, Err(icc2lut::Error::NotIcc(_))));
}
#[test] fn printer_profile_rejected() {                         // Review Focus 2
    assert!(matches!(MonitorProfile::open(Path::new(PRINTER_CMYK)), Err(icc2lut::Error::NotMonitor(_))));
}
#[test] fn huge_meta_count_returns_promptly() {
    let mut b = std::fs::read(SYNTH_A).unwrap();
    let (_, off, _) = find_tag(&b, b"meta");
    b[off + 8..off + 12].copy_from_slice(&0x00FF_FFFFu32.to_be_bytes());
    let r = MonitorProfile::open(&write_temp("huge_count.icc", &b));
    assert!(r.is_ok() || matches!(r, Err(icc2lut::Error::NotIcc(_) | icc2lut::Error::Unsupported(_))));
}
#[test] fn calibrite_vcgt_matches_raw_table() {
    let b = std::fs::read(SYNTH_A).unwrap();
    let (_, off, _) = find_tag(&b, b"vcgt");
    let u16at = |o: usize| u16::from_be_bytes([b[o], b[o + 1]]) as usize;
    assert_eq!(u32::from_be_bytes(b[off + 8..off + 12].try_into().unwrap()), 0);   // 표 형식
    assert_eq!((u16at(off + 12), u16at(off + 14), u16at(off + 16)), (3, 256, 2));
    let v = MonitorProfile::open(Path::new(SYNTH_A)).unwrap().vcgt().unwrap();
    for k in 0..256 {
        let o = v.apply([k as f64 / 255.0; 3]);
        for c in 0..3 {
            let raw = u16at(off + 18 + 2 * (c * 256 + k)) as f64 / 65535.0;
            assert!((o[c] - raw).abs() < 1e-12, "k={k} c={c}");
        }
    }
}
#[test] fn profile_without_vcgt_has_none() {
    assert!(MonitorProfile::open(&calibrite_without_vcgt()).unwrap().vcgt().is_none());
}
#[test] fn non_ascii_dir_opens() {
    assert_eq!(MonitorProfile::open(&calibrite_in_non_ascii_dir()).unwrap().version(), (4, 4));
}
#[test] fn vcgt_with_one_entry_is_rejected_not_panicking() {
    let mut b = std::fs::read(SYNTH_A).unwrap();
    let n = u32::from_be_bytes(b[128..132].try_into().unwrap()) as usize;
    let e = (0..n).map(|k| 132 + 12 * k).find(|&e| &b[e..e + 4] == b"vcgt").unwrap();
    let off = u32::from_be_bytes(b[e + 4..e + 8].try_into().unwrap()) as usize;
    b[off + 14..off + 16].copy_from_slice(&1u16.to_be_bytes());   // 표 형식: 8(형식) + 4(표 종류) + 2(채널) 뒤가 항목 수
    let path = std::env::temp_dir().join("icc2lut_vcgt_count1.icc");
    std::fs::write(&path, &b).unwrap();
    let r = MonitorProfile::open(&path);
    assert!(matches!(r, Err(icc2lut::Error::NotIcc(_))));
}

#[test] fn structure_check_passes_samples() {
    for p in [SYNTH_A, SYNTH_B] { MonitorProfile::open(Path::new(p)).unwrap_or_else(|e| panic!("{p}: {e}")); }
}
#[test] fn missing_required_tag_rejected() {
    let mut b = std::fs::read(SYNTH_A).unwrap();
    let (e, _, _) = find_tag(&b, b"rXYZ");
    b[e..e + 4].copy_from_slice(b"xXYZ");
    assert!(matches!(MonitorProfile::open(&write_temp("no_rxyz.icc", &b)), Err(icc2lut::Error::NotIcc(_))));
}
#[test] fn colorant_sum_off_rejected() {
    let mut b = std::fs::read(SYNTH_A).unwrap();
    let (_, off, _) = find_tag(&b, b"rXYZ");
    let x = u32::from_be_bytes(b[off + 8..off + 12].try_into().unwrap()) + (0.05 * 65536.0) as u32;
    b[off + 8..off + 12].copy_from_slice(&x.to_be_bytes());
    assert!(matches!(MonitorProfile::open(&write_temp("sum_off.icc", &b)), Err(icc2lut::Error::NotIcc(_))));
}
#[test] fn decreasing_vcgt_rejected() {
    let mut b = std::fs::read(SYNTH_A).unwrap();
    let (_, off, _) = find_tag(&b, b"vcgt");
    b[off + 18 + 2 * 100..off + 18 + 2 * 100 + 2].copy_from_slice(&0u16.to_be_bytes());   // 빨강 100번째 항목을 0으로
    assert!(matches!(MonitorProfile::open(&write_temp("vcgt_down.icc", &b)), Err(icc2lut::Error::NotIcc(_))));
}
#[test] fn bad_para_function_rejected() {
    let mut b = std::fs::read(SYNTH_A).unwrap();
    let (_, off, _) = find_tag(&b, b"gTRC");
    b[off + 8..off + 10].copy_from_slice(&9u16.to_be_bytes());
    assert!(matches!(MonitorProfile::open(&write_temp("bad_func.icc", &b)), Err(icc2lut::Error::NotIcc(_))));
}
#[test] fn sha256_of_profile_matches_file() {
    let p = MonitorProfile::open(Path::new(SYNTH_A)).unwrap();
    assert_eq!(p.sha256(), icc2lut::sha256::digest(&std::fs::read(SYNTH_A).unwrap()));
}

/// 배포 전 퍼징의 대신(개정 2, Task 5b): Windows MSVC에서 cargo-fuzz가 돌지 않아 시드 고정 무작위 변형으로 대신한다.
/// 샘플 둘을 10만 번 망가뜨려 from_bytes에 넣는다. 멈춤(panic)이 없고 한 번에 2초를 넘지 않아야 한다.
/// 실행: cargo test --release -- --ignored mutated_profiles_never_panic --nocapture
#[test] #[ignore] fn mutated_profiles_never_panic() {
    let samples: Vec<Vec<u8>> = [SYNTH_A, SYNTH_B].iter().map(|p| std::fs::read(p).unwrap()).collect();
    let mut s: u64 = 0x1CC2_1ED0_0D5E_ED01;            // splitmix64, 시드 고정
    let mut rnd = move || { s = s.wrapping_add(0x9E37_79B9_7F4A_7C15); let mut z = s; z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9); z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB); z ^ (z >> 31) };
    let (mut ok, mut err, mut slowest) = (0u32, 0u32, std::time::Duration::ZERO);
    for i in 0..100_000u32 {
        let mut b = samples[(rnd() % 2) as usize].clone();
        for _ in 0..1 + rnd() % 8 {
            let at = if rnd() % 2 == 0 { (rnd() % 400) as usize } else { (rnd() % b.len() as u64) as usize };   // 앞쪽(머리·태그표)을 더 자주
            let at = at.min(b.len() - 1);
            match rnd() % 7 {
                0 => b[at] ^= 1 << (rnd() % 8),
                1 => b[at] = rnd() as u8,
                2 => b[at] = 0,
                3 => b[at] = 0xFF,
                4 => { let v = [0u32, 1, 0x7FFF_FFFF, 0x8000_0000, 0xFFFF_FFFF, 0xFFFF_FFF4][(rnd() % 6) as usize].to_be_bytes(); for k in 0..4.min(b.len() - at) { b[at + k] = v[k] } }
                5 => b.truncate((rnd() % b.len() as u64) as usize + 1),
                _ => { let extra: Vec<u8> = (0..rnd() % 64).map(|_| rnd() as u8).collect(); b.splice(at..at, extra); }
            }
        }
        let t = std::time::Instant::now();
        match MonitorProfile::from_bytes(b, Path::new("mutated.icc")) { Ok(_) => ok += 1, Err(_) => err += 1 }
        let d = t.elapsed(); slowest = slowest.max(d);
        assert!(d.as_secs() < 2, "반복 {i}: {d:?}");
    }
    println!("100000 iterations: ok {ok}, err {err}, slowest {slowest:?}");
}
