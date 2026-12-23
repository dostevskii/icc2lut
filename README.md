<div align="center">

# icc2lut

**monitor profile to DaVinci Resolve LUT**

Turns the ICC v4 profile that Calibrite PROFILER made for your monitor
into a monitor 3D LUT (`.cube`) for viewing DaVinci Resolve through DeckLink.

**[▶ Download icc2lut.exe — latest release](../../releases/latest)**

</div>

---

![icc2lut — profile summary and LUT build](docs/screenshots/build.png)

## What is icc2lut?

Calibrite PROFILER calibrates a monitor and saves an ICC v4 profile, but it does not make a LUT
for DaVinci Resolve. A DeckLink output also bypasses the graphics card, so the correction curve
that the profile loads there never reaches the picture. icc2lut reads the profile and writes one
`.cube` file that holds both the colour conversion and that curve.

It follows one rule: **profile = LUT**. The profile is the reference, and the LUT holds only what
the profile says. Feed a LUT value back through the profile and you get the Rec.709 / BT.1886
colour that was asked for. The worst error measured on in-gamut points is ΔE2000 0.00004.

> **Calibrite PROFILER only, ICC v4 only.** ICC v2 profiles and profiles from other software
> (DisplayCAL, ArgyllCMS and so on) are rejected with an error.

## Screenshots

| `--info` — profile summary | The `.cube` file | Refused inputs |
| --- | --- | --- |
| ![Profile summary](docs/screenshots/info.png) | ![Cube file header](docs/screenshots/cube.png) | ![Error messages](docs/screenshots/refuse.png) |

## Features

- **Keeps your white** — by default D65 is mapped to the white your monitor was calibrated to.
  `--white absolute` makes real D65 instead and may lose some gamut
- **Correction curve inside** — the profile's `vcgt` curve goes into the LUT, because DeckLink
  does not pass through the graphics card. `--no-vcgt` leaves it out
- **Input check** — the input must match, byte for byte, the file of the same name that Calibrite
  PROFILER saved. If it does not, icc2lut stops. There is no option to turn this off
- **Traceable output** — the `.cube` header records the options, the input SHA-256 and the matched
  Calibrite file. Full paths are never written
- **Fast** — about 0.3 s for 33 points and about 2.1 s for 65 points on the author's PC
- **No installer** — one `icc2lut.exe`, with no Visual C++ Redistributable needed

## Usage

There is no window — icc2lut is a command-line program. Messages are in Korean. Open PowerShell
in the folder that holds `icc2lut.exe`:

```powershell
$profiles = "$env:LOCALAPPDATA\Calibrite\calibrite PROFILER\3.1.3\profiles"
.\icc2lut.exe "$profiles\MyMonitor.icc" --resolve
```

Replace `3.1.3` with your PROFILER version and `MyMonitor.icc` with your profile. Then pick the
LUT in Resolve as the video monitor lookup table.

| Option | Result |
| --- | --- |
| `-o out.cube` | Output file. Default: `<profile>_Rec709_BT1886_33.cube` in the current folder |
| `--size 17\|33\|65` | LUT points per side. Default 33 |
| `--trc bt1886\|gamma` | Transfer curve. Default `bt1886` |
| `--gamma g` | Gamma value for `--trc gamma`. Default 2.4 |
| `--white relative\|absolute` | Monitor's own white, or real D65. Default `relative` |
| `--no-vcgt` | Leave out the graphics-card correction curve |
| `--resolve` | Also copy the LUT to `C:\ProgramData\Blackmagic Design\DaVinci Resolve\Support\LUT\icc2lut\` |
| `--force` | Overwrite an existing file |
| `--info` | Print a profile summary and build nothing |
| `--version` | Print the version |

Errors end with exit code 1.

## How the LUT is computed

1. The signal goes through BT.1886 (or the gamma you gave) to linear Rec.709, then to XYZ
2. The white is adapted: Bradford from D65 to the profile's D50 for `relative`, or the profile's
   own adaptation matrix with a brightness scale that fits the gamut for `absolute`
3. Little CMS inverts the profile, and Newton steps refine the result against the profile's
   forward model
4. The `vcgt` curve is applied last and the result is written with red changing fastest

BT.1886 needs a black level. icc2lut takes it from the profile, never from a separate measurement.
Colours outside the monitor's gamut are clipped, and their number is printed and recorded.

## Checked results

| Check | Result |
| --- | --- |
| LUT back through the profile, 3 different Calibrite profiles | Worst ΔE2000 0.00004 (limit 0.05) |
| Independent numpy calculation, in-gamut points | Largest difference 0.0000007 (limit 0.00001) |
| 100,000 randomly damaged profiles | No crash |
| Resolve through DeckLink | Checked by eye by the author, not measured with a colorimeter |

## Tech stack

- [Rust](https://www.rust-lang.org) (2024 edition)
- [lcms2](https://crates.io/crates/lcms2) — Rust binding that builds [Little CMS](https://www.littlecms.com/) from source, MIT
- Python + numpy — independent check only, not part of the program
- Standards: ITU-R BT.1886 (03/2011), Adobe Cube LUT Specification 1.0 (2013)

Licence texts of the bundled libraries are in [THIRD-PARTY-LICENSES.txt](THIRD-PARTY-LICENSES.txt).

## Project structure

```
src/
├── main.rs              # Command line
├── lib.rs               # build_lut: the whole calculation
├── profile.rs           # ICC reading and structure checks, vcgt
├── saved.rs             # Comparison with the profile Calibrite PROFILER saved
├── engine.rs            # Little CMS transforms and Newton refinement
├── transfer.rs          # BT.1886 and gamma
├── color.rs             # Matrices, Bradford adaptation
├── cube.rs              # .cube writer
└── sha256.rs            # SHA-256
tests/                   # Rust tests, tests/oracle/ is the numpy check
testdata/                # Two synthetic profiles for the tests, and the script that makes them
fuzz/                    # cargo-fuzz target
build-release.ps1        # Release build → dist/
```

## Getting started

```powershell
cargo test               # tests (debug build, Windows)
.\build-release.ps1      # release build → dist\
```

Use `build-release.ps1` for anything you hand out. It keeps the Windows user name and build folder
out of the exe. The longer checks run with `cargo test --release -- --ignored --nocapture` and also
read the profiles that Calibrite PROFILER saved on your PC.

## Versions

Versions follow [Semantic Versioning](https://semver.org), and [CHANGELOG.md](CHANGELOG.md) lists
the changes. To release a version: change `version` in `Cargo.toml`, add it to the changelog, run
the tests and `build-release.ps1`, commit, tag `vX.Y.Z`, and publish a GitHub release with the
files in `dist\`.

To check a download, compare these two values. This shows that the file is not corrupted, not who
built it.

```powershell
(Get-FileHash .\icc2lut.exe -Algorithm SHA256).Hash.ToLower()
Get-Content .\SHA256SUMS.txt
```

## Known limitations

- The LUT is only as good as the profile. In a rough check of one Calibrite profile, its own
  measurements differed from it by about 2.6 ΔE76 on average, and it treats black as zero although
  the measured black was about 0.11 cd/m². icc2lut does not correct this
- The graphics card and DeckLink are assumed to give the monitor the same signal, in full range
- Only matrix-type Calibrite profiles have been seen. Table-type (A2B) ones are untested
- Rec.709 only: no HDR, Rec.2020 or ACES input
- `icc2lut.exe` is not code-signed, so Windows may show a warning when you first run it
- The `cargo-fuzz` target builds but did not run on the author's Windows PC. The test with randomly
  damaged profiles stands in for it

## License

© 2026 John HB / FRAMEWORKS

icc2lut is free software under the [GNU General Public License v3.0 only](LICENSE). It comes with no
warranty. Bundled libraries keep their own licenses: see
[THIRD-PARTY-LICENSES.txt](THIRD-PARTY-LICENSES.txt).

---

# 한국어

## icc2lut이란?

Calibrite PROFILER는 모니터를 보정하고 ICC v4 프로파일을 저장하지만, DaVinci Resolve용 LUT은
만들지 않습니다. 또 DeckLink 출력은 그래픽카드를 거치지 않아서, 프로파일이 그래픽카드에 거는 보정
곡선이 화면에 반영되지 않습니다. icc2lut은 프로파일을 읽어 색 변환과 이 보정 곡선을 함께 담은
`.cube` 파일 하나를 만듭니다.

기준은 하나, **프로파일 = LUT**입니다. 프로파일이 기준이고, LUT에는 프로파일이 말하는 것만
담습니다. LUT 값을 프로파일에 다시 넣으면 요청한 Rec.709 / BT.1886 색이 나옵니다. 색역 안에서 잰
최대 오차는 ΔE2000 0.00004입니다.

> **Calibrite PROFILER 전용, ICC v4 전용입니다.** ICC v2 프로파일과 다른 프로그램(DisplayCAL,
> ArgyllCMS 등)이 만든 프로파일은 오류로 거부합니다.

## 스크린샷

| `--info` — 프로파일 요약 | `.cube` 파일 | 거부하는 입력 |
| --- | --- | --- |
| ![프로파일 요약](docs/screenshots/info.png) | ![cube 파일 머리](docs/screenshots/cube.png) | ![오류 메시지](docs/screenshots/refuse.png) |

## 주요 기능

- **모니터의 흰색 유지** — 기본으로 D65를 보정해 둔 모니터의 흰색으로 보냅니다.
  `--white absolute`는 실제 D65로 만들며, 색역을 조금 잃을 수 있습니다
- **보정 곡선 포함** — DeckLink는 그래픽카드를 거치지 않으므로 프로파일의 `vcgt` 곡선을 LUT에
  넣습니다. `--no-vcgt`로 뺄 수 있습니다
- **입력 확인** — 입력은 Calibrite PROFILER가 저장한 같은 이름의 파일과 바이트까지 같아야 합니다.
  다르면 멈추며, 끄는 옵션은 없습니다
- **추적할 수 있는 결과** — `.cube` 머리에 옵션, 입력 SHA-256, 대조한 Calibrite 파일을 적습니다.
  전체 경로는 적지 않습니다
- **빠른 속도** — 제작자 PC에서 33포인트 약 0.3초, 65포인트 약 2.1초
- **설치 없음** — `icc2lut.exe` 하나이며, Visual C++ 재배포 패키지가 필요 없습니다

## 사용법

창이 없는 명령줄 프로그램이고, 메시지는 한국어로 나옵니다. `icc2lut.exe`가 있는 폴더에서
PowerShell을 엽니다:

```powershell
$profiles = "$env:LOCALAPPDATA\Calibrite\calibrite PROFILER\3.1.3\profiles"
.\icc2lut.exe "$profiles\MyMonitor.icc" --resolve
```

`3.1.3`은 쓰시는 PROFILER 버전으로, `MyMonitor.icc`는 프로파일 이름으로 바꿉니다. 그다음
Resolve에서 이 LUT을 비디오 모니터 룩업 테이블로 고릅니다.

| 옵션 | 결과 |
| --- | --- |
| `-o out.cube` | 출력 파일. 기본은 현재 폴더의 `<프로파일>_Rec709_BT1886_33.cube` |
| `--size 17\|33\|65` | 한 변의 포인트 수. 기본 33 |
| `--trc bt1886\|gamma` | 전달 곡선. 기본 `bt1886` |
| `--gamma g` | `--trc gamma`의 감마 값. 기본 2.4 |
| `--white relative\|absolute` | 모니터 자신의 흰색 또는 실제 D65. 기본 `relative` |
| `--no-vcgt` | 그래픽카드 보정 곡선을 넣지 않음 |
| `--resolve` | LUT을 `C:\ProgramData\Blackmagic Design\DaVinci Resolve\Support\LUT\icc2lut\`에도 복사 |
| `--force` | 이미 있는 파일을 덮어씀 |
| `--info` | LUT을 만들지 않고 프로파일 요약만 보임 |
| `--version` | 버전을 보임 |

오류가 나면 종료 코드 1로 끝납니다.

## 계산 방법

1. 신호를 BT.1886(또는 지정한 감마)으로 선형 Rec.709로 바꾸고 XYZ로 옮깁니다
2. 흰색을 맞춥니다. `relative`는 D65를 프로파일의 D50으로 Bradford 변환하고, `absolute`는
   프로파일의 적응 행렬에 색역 안에 들어가는 밝기 비율을 곱합니다
3. Little CMS로 프로파일을 역변환하고, 프로파일 정방향 모델에 맞춰 뉴턴법으로 다듬습니다
4. 마지막으로 `vcgt` 곡선을 걸고, 빨강이 가장 빨리 바뀌는 순서로 씁니다

BT.1886에 필요한 검은색은 따로 잰 값이 아니라 프로파일에서 가져옵니다. 모니터 색역 밖의 색은
자르고, 그 개수를 화면과 파일에 남깁니다.

## 확인한 결과

| 확인 | 결과 |
| --- | --- |
| LUT을 프로파일로 되돌리기, 서로 다른 Calibrite 프로파일 3개 | 최대 ΔE2000 0.00004 (합격선 0.05) |
| numpy로 따로 계산해 비교, 색역 안 | 최대 차이 0.0000007 (합격선 0.00001) |
| 무작위로 망가뜨린 프로파일 10만 개 | 비정상 종료 없음 |
| DeckLink로 본 Resolve 화면 | 제작자가 눈으로 확인. 측색기로 잰 값은 아님 |

## 기술 스택

- [Rust](https://www.rust-lang.org) (2024 에디션)
- [lcms2](https://crates.io/crates/lcms2) — [Little CMS](https://www.littlecms.com/)를 소스째 빌드하는 Rust 연결, MIT
- Python + numpy — 독립 검증에만 쓰며 프로그램에는 들어가지 않습니다
- 규격: ITU-R BT.1886 (03/2011), Adobe Cube LUT Specification 1.0 (2013)

함께 들어간 라이브러리의 라이선스 전문은 [THIRD-PARTY-LICENSES.txt](THIRD-PARTY-LICENSES.txt)에
있습니다.

## 프로젝트 구조

```
src/
├── main.rs              # 명령줄
├── lib.rs               # build_lut: 전체 계산
├── profile.rs           # ICC 읽기와 구조 검사, vcgt
├── saved.rs             # Calibrite PROFILER가 저장한 프로파일과 대조
├── engine.rs            # Little CMS 변환과 뉴턴 다듬기
├── transfer.rs          # BT.1886과 감마
├── color.rs             # 행렬, Bradford 변환
├── cube.rs              # .cube 쓰기
└── sha256.rs            # SHA-256
tests/                   # Rust 시험, tests/oracle/은 numpy 검증
testdata/                # 시험용 가상 프로파일 2개와 만드는 스크립트
fuzz/                    # cargo-fuzz 대상
build-release.ps1        # 릴리스 빌드 → dist/
```

## 빌드

```powershell
cargo test               # 시험 (디버그 빌드, Windows)
.\build-release.ps1      # 릴리스 빌드 → dist\
```

배포할 파일은 `build-release.ps1`로 만듭니다. exe에 Windows 사용자 이름과 빌드 폴더가 들어가지
않게 합니다. 오래 걸리는 확인은 `cargo test --release -- --ignored --nocapture`로 돌리며, 이 PC에
Calibrite PROFILER가 저장한 프로파일도 함께 읽습니다.

## 버전

버전은 [유의적 버전](https://semver.org/lang/ko/)을 따르고, 바뀐 내용은 [CHANGELOG.md](CHANGELOG.md)에
적습니다. 새 버전을 낼 때는 `Cargo.toml`의 `version`을 바꾸고 변경 기록을 적은 뒤, 시험과
`build-release.ps1`을 돌립니다. 그다음 커밋하고 `vX.Y.Z` 태그를 달아 `dist\`의 파일로 GitHub
릴리스를 냅니다.

내려받은 파일은 아래 두 값을 비교해 확인합니다. 파일이 깨지지 않았음을 보여 줄 뿐, 누가 만들었는지는
보여 주지 않습니다.

```powershell
(Get-FileHash .\icc2lut.exe -Algorithm SHA256).Hash.ToLower()
Get-Content .\SHA256SUMS.txt
```

## 알려진 제한

- LUT의 정확도는 프로파일을 넘지 못합니다. Calibrite 프로파일 하나를 대략 확인했을 때, 그 안의
  실측값과 평균 약 2.6 ΔE76 차이가 났고, 실측 검은색이 약 0.11 cd/m²인데도 0으로 다룹니다.
  icc2lut은 이를 고치지 않습니다
- 그래픽카드와 DeckLink가 모니터에 같은 신호를 준다고 가정하며, 범위는 Full입니다
- 지금까지 본 Calibrite 프로파일은 모두 행렬형입니다. 표 형식(A2B)은 시험하지 못했습니다
- Rec.709만 지원합니다. HDR, Rec.2020, ACES 입력은 없습니다
- `icc2lut.exe`에는 코드 서명이 없어 처음 실행할 때 Windows가 경고할 수 있습니다
- `cargo-fuzz` 대상은 빌드되지만 제작자의 Windows PC에서 실행되지 않았습니다. 무작위로 망가뜨린
  프로파일 시험으로 대신했습니다

## 라이선스

© 2026 John HB / FRAMEWORKS

icc2lut은 [GNU General Public License v3.0](LICENSE)(이 버전만)을 따르는 자유 소프트웨어이며, 보증은
없습니다. 함께 들어간 라이브러리는 각자의 라이선스를 따릅니다:
[THIRD-PARTY-LICENSES.txt](THIRD-PARTY-LICENSES.txt).

---

<div align="center">

© 2026 John HB / FRAMEWORKS · producer@frwks.studio · Code: GPL-3.0

</div>
