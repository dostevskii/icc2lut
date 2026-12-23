# Changelog

Versions follow [Semantic Versioning](https://semver.org). Each version is a git tag (`vX.Y.Z`) with a GitHub release of the same name.

## 0.1.0 - 2026-12-23

First release, under the GNU General Public License v3.0 only.

- Turns a Calibrite PROFILER ICC v4 monitor profile into a DaVinci Resolve monitor 3D LUT (`.cube`), 17, 33 or 65 points
- Rec.709 with BT.1886 or a plain gamma, relative or absolute white, `vcgt` included by default
- Stops unless the input is byte for byte the profile Calibrite PROFILER saved
- `--info`, `--resolve`, `--force`, `--version`
- `icc2lut.exe` has the C runtime linked in, so it does not need the Visual C++ Redistributable
