#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Trc {
    Bt1886,
    Gamma(f64),
}

/// Display EOTF with white luminance L_W = 1 and black level `lb` (relative to white).
pub fn eotf(trc: Trc, v: f64, lb: f64) -> f64 {
    match trc {
        Trc::Gamma(g) => v.powf(g),
        Trc::Bt1886 => {
            let g = 2.4;
            let (w, k) = (1.0f64, lb.powf(1.0 / g));
            let d = w.powf(1.0 / g) - k;
            d.powf(g) * (v + k / d).max(0.0).powf(g)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bt1886_values() {
        let cases = [(0.0, 0.0, 0.0), (0.1, 0.0, 0.003981071705534974), (0.5, 0.0, 0.18946457081379978), (1.0, 0.0, 1.0),
                     (0.0, 0.0011, 0.0011), (0.1, 0.0011, 0.010988736126555279), (0.5, 0.0011, 0.21716916572042952), (1.0, 0.0011, 1.0)];
        for (v, lb, l) in cases { assert!((eotf(Trc::Bt1886, v, lb) - l).abs() < 1e-12, "v={v} lb={lb}"); }
    }

    #[test]
    fn gamma_ignores_black() {
        assert!((eotf(Trc::Gamma(2.2), 0.5, 0.0011) - 0.5f64.powf(2.2)).abs() < 1e-15);
    }
}
