use crate::Lut;
use std::io::Write;
use std::path::Path;

/// Adobe Cube 1.0: 주석(# ...) → 키워드 → 표. 빨강이 가장 빨리 바뀐다. LF만, ASCII 0x20~0x7E만, 한 줄 250바이트 이하.
pub fn write_cube(path: &Path, lut: &Lut, comments: &[String]) -> std::io::Result<()> {
    let mut s = String::new();
    for c in comments {
        let mut line: String = c.chars().map(|ch| if (' '..='~').contains(&ch) { ch } else { '?' }).collect();
        line.insert_str(0, "# ");
        line.truncate(250);
        s.push_str(&line);
        s.push('\n');
    }
    s.push_str(&format!("LUT_3D_SIZE {}\nDOMAIN_MIN 0.0 0.0 0.0\nDOMAIN_MAX 1.0 1.0 1.0\n", lut.size));
    for v in &lut.rgb {
        s.push_str(&format!("{:.6} {:.6} {:.6}\n", v[0], v[1], v[2]));
    }
    std::fs::File::create(path)?.write_all(s.as_bytes())
}
