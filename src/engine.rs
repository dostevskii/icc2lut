use crate::color::{Vec3, inverse, mul};
use crate::profile::MonitorProfile;
use crate::{Error, Result};
use lcms2::{Flags, Intent, PixelFormat, Profile, Transform};

const MAX_ITER: usize = 20;
const STOP: f64 = 1e-10;
const CONVERGED: f64 = 1e-6;
const H: f64 = 1e-5;

/// 프로파일의 정방향 모델(RGB→PCS XYZ)과 그것을 뒤집는 뉴턴 역변환.
pub struct Engine {
    fwd: Transform<Vec3, Vec3>,
    inv: Transform<Vec3, Vec3>,
}

pub struct Inverse {
    pub rgb: Vec3,
    pub clipped: bool,
    pub converged: bool,
}

fn lcms_err(e: lcms2::Error) -> Error { Error::Lcms(e.to_string()) }

fn linf(v: Vec3) -> f64 { v.iter().fold(0.0, |m, c| f64::max(m, c.abs())) }

fn det(m: &[[f64; 3]; 3]) -> f64 {
    m[0][0] * (m[1][1] * m[2][2] - m[1][2] * m[2][1]) - m[0][1] * (m[1][0] * m[2][2] - m[1][2] * m[2][0])
        + m[0][2] * (m[1][0] * m[2][1] - m[1][1] * m[2][0])
}

impl Engine {
    pub fn new(p: &MonitorProfile) -> Result<Engine> {
        let xyz = Profile::new_xyz();
        let mk = |a: &Profile, fa, b: &Profile, fb| {
            Transform::new_flags(a, fa, b, fb, Intent::RelativeColorimetric, Flags::NO_OPTIMIZE).map_err(lcms_err)
        };
        Ok(Engine {
            fwd: mk(p.lcms(), PixelFormat::RGB_DBL, &xyz, PixelFormat::XYZ_DBL)?,
            inv: mk(&xyz, PixelFormat::XYZ_DBL, p.lcms(), PixelFormat::RGB_DBL)?,
        })
    }

    pub fn forward(&self, rgb: &[Vec3]) -> Vec<Vec3> {
        let mut out = vec![[0.0; 3]; rgb.len()];
        self.fwd.transform_pixels(rgb, &mut out);
        out
    }

    pub fn black_white_y(&self) -> (f64, f64) {
        let o = self.forward(&[[0.0; 3], [1.0; 3]]);
        (o[0][1], o[1][1])
    }

    /// lcms 역변환으로 출발해, 정방향 모델에 대해 뉴턴법으로 다듬는다.
    // ponytail: 단일 스레드. Task 7에서 65포인트가 5초를 넘으면 std::thread::scope로 점을 나누고 스레드마다 Engine을 만든다.
    pub fn inverse(&self, xyz: &[Vec3]) -> Vec<Inverse> {
        let n = xyz.len();
        let mut rgb = vec![[0.0; 3]; n];
        self.inv.transform_pixels(xyz, &mut rgb);
        for p in &mut rgb { *p = p.map(|c| c.clamp(0.0, 1.0)); }
        let mut err = vec![f64::INFINITY; n];
        let mut active: Vec<usize> = (0..n).collect();

        for iter in 0..=MAX_ITER {
            let cur: Vec<Vec3> = active.iter().map(|&i| rgb[i]).collect();
            let f0 = self.forward(&cur);
            let mut next = Vec::new();
            let mut f_next = Vec::new();
            for (k, &i) in active.iter().enumerate() {
                let f = [f0[k][0] - xyz[i][0], f0[k][1] - xyz[i][1], f0[k][2] - xyz[i][2]];
                let e = linf(f);
                err[i] = e;
                if e > STOP { next.push(i); f_next.push((f, f0[k])); }
            }
            active = next;
            if iter == MAX_ITER || active.is_empty() { break; }

            let step: Vec<f64> = active.iter().map(|&i| (0..3).map(|k| if rgb[i][k] + H > 1.0 { -H } else { H }).collect::<Vec<_>>())
                .flatten().collect();
            let cols: Vec<Vec<Vec3>> = (0..3).map(|k| {
                let pts: Vec<Vec3> = active.iter().enumerate().map(|(a, &i)| {
                    let mut p = rgb[i]; p[k] += step[a * 3 + k]; p
                }).collect();
                self.forward(&pts)
            }).collect();

            let mut still = Vec::new();
            for (a, &i) in active.iter().enumerate() {
                let (f, f0) = f_next[a];
                let mut j = [[0.0; 3]; 3];
                for k in 0..3 { for r in 0..3 { j[r][k] = (cols[k][a][r] - f0[r]) / step[a * 3 + k]; } }
                if det(&j).abs() < 1e-14 { continue; }
                let d = mul(&inverse(&j), f);
                for k in 0..3 { rgb[i][k] = (rgb[i][k] - d[k]).clamp(0.0, 1.0); }
                still.push(i);
            }
            active = still; // det 때문에 멈춘 점은 rgb가 그대로이므로 err도 그대로 유효하다.
        }
        rgb.iter().zip(&err).map(|(&rgb, &e)| {
            let converged = e <= CONVERGED;
            let clipped = !converged && rgb.iter().any(|&c| c <= 0.0 || c >= 1.0);
            Inverse { rgb, clipped, converged }
        }).collect()
    }
}
