pub type Vec3 = [f64; 3];
pub type Mat3 = [[f64; 3]; 3];

pub const D50_PCS: Vec3 = [0.9642, 1.0, 0.8249];

pub fn d65() -> Vec3 {
    xy_to_xyz(0.3127, 0.3290)
}

pub fn xy_to_xyz(x: f64, y: f64) -> Vec3 {
    [x / y, 1.0, (1.0 - x - y) / y]
}

pub fn mul(m: &Mat3, v: Vec3) -> Vec3 {
    std::array::from_fn(|i| m[i][0] * v[0] + m[i][1] * v[1] + m[i][2] * v[2])
}

pub fn matmul(a: &Mat3, b: &Mat3) -> Mat3 {
    std::array::from_fn(|i| std::array::from_fn(|j| (0..3).map(|k| a[i][k] * b[k][j]).sum()))
}

pub fn inverse(m: &Mat3) -> Mat3 {
    let c = |r0: usize, r1: usize, c0: usize, c1: usize| m[r0][c0] * m[r1][c1] - m[r0][c1] * m[r1][c0];
    let cof = [
        [c(1, 2, 1, 2), -c(1, 2, 0, 2), c(1, 2, 0, 1)],
        [-c(0, 2, 1, 2), c(0, 2, 0, 2), -c(0, 2, 0, 1)],
        [c(0, 1, 1, 2), -c(0, 1, 0, 2), c(0, 1, 0, 1)],
    ];
    let det = m[0][0] * cof[0][0] + m[0][1] * cof[0][1] + m[0][2] * cof[0][2];
    // adjugate = transpose of cofactors
    std::array::from_fn(|i| std::array::from_fn(|j| cof[j][i] / det))
}

pub fn rec709_to_xyz() -> Mat3 {
    let r = xy_to_xyz(0.64, 0.33);
    let g = xy_to_xyz(0.30, 0.60);
    let b = xy_to_xyz(0.15, 0.06);
    let p: Mat3 = [[r[0], g[0], b[0]], [r[1], g[1], b[1]], [r[2], g[2], b[2]]];
    let s = mul(&inverse(&p), d65());
    std::array::from_fn(|i| std::array::from_fn(|j| p[i][j] * s[j]))
}

const BRADFORD: Mat3 = [[0.8951, 0.2664, -0.1614], [-0.7502, 1.7135, 0.0367], [0.0389, -0.0685, 1.0296]];

pub fn bradford(src_white: Vec3, dst_white: Vec3) -> Mat3 {
    let s = mul(&BRADFORD, src_white);
    let d = mul(&BRADFORD, dst_white);
    let diag: Mat3 = [[d[0] / s[0], 0.0, 0.0], [0.0, d[1] / s[1], 0.0], [0.0, 0.0, d[2] / s[2]]];
    matmul(&inverse(&BRADFORD), &matmul(&diag, &BRADFORD))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rec709_matrix() {
        let m = rec709_to_xyz();
        let e = [[0.412390799266, 0.357584339384, 0.180480788402],
                 [0.212639005872, 0.715168678768, 0.072192315361],
                 [0.019330818716, 0.119194779795, 0.950532152250]];
        for i in 0..3 { for j in 0..3 { assert!((m[i][j] - e[i][j]).abs() < 1e-11); } }
    }

    #[test]
    fn bradford_d65_to_d50() {
        let a = bradford(d65(), D50_PCS);
        let e = [[ 1.047886003223, 0.022918765175, -0.050216095312],
                 [ 0.029581782498, 0.990483518491, -0.017078707704],
                 [-0.009251880839, 0.015072607487,  0.751678133618]];
        for i in 0..3 { for j in 0..3 { assert!((a[i][j] - e[i][j]).abs() < 1e-11); } }
        let w = mul(&a, d65());
        for k in 0..3 { assert!((w[k] - D50_PCS[k]).abs() < 1e-12); }
    }

    #[test]
    fn inverse_roundtrip() {
        let m = rec709_to_xyz();
        let i = matmul(&m, &inverse(&m));
        for r in 0..3 { for c in 0..3 { assert!((i[r][c] - if r == c { 1.0 } else { 0.0 }).abs() < 1e-14); } }
    }
}
