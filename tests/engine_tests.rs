mod common; use common::*; use icc2lut::engine::Engine; use icc2lut::profile::MonitorProfile; use std::path::Path;
#[test] fn calibrite_black_white() {
    let e = Engine::new(&MonitorProfile::open(Path::new(SYNTH_A)).unwrap()).unwrap();
    let (b, w) = e.black_white_y();
    assert!(b.abs() < 1e-9 && (w - 1.0).abs() < 1e-5);
}
#[test] fn synthetic_b_black_white() {
    let e = Engine::new(&MonitorProfile::open(Path::new(SYNTH_B)).unwrap()).unwrap();
    let (b, w) = e.black_white_y();
    assert!(b >= 0.0 && b < 0.01 && w > 0.99 && w < 1.01);
}
#[test] fn roundtrip_in_gamut_both_profiles() {
    for path in [SYNTH_A, SYNTH_B] {
        let e = Engine::new(&MonitorProfile::open(Path::new(path)).unwrap()).unwrap();
        let grid = grid(17);
        let xyz = e.forward(&grid);
        let inv = e.inverse(&xyz);
        let back = e.forward(&inv.iter().map(|i| i.rgb).collect::<Vec<_>>());
        let worst = xyz.iter().zip(&back).map(|(a, b)| delta_e2000(*a, *b)).fold(0.0, f64::max);
        println!("{path}: worst dE2000 {worst}, nonconverged {}", inv.iter().filter(|i| !i.converged).count());
        assert!(worst <= 0.05, "{path}: worst dE2000 {worst}");
        assert!(inv.iter().all(|i| i.converged && !i.clipped), "{path}");
    }
}
#[test] fn out_of_gamut_is_clipped_not_panicking() {
    let e = Engine::new(&MonitorProfile::open(Path::new(SYNTH_A)).unwrap()).unwrap();
    let r = &e.inverse(&[[2.0, 0.0, 0.0]])[0];
    assert!(r.clipped && r.rgb.iter().all(|c| (0.0..=1.0).contains(c)));
}
