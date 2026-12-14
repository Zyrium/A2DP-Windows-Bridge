---
title: 빌드
layout: default
parent: 홈
nav_order: 3
---

# 소스에서 빌드
{: .no_toc }

## 목차
{: .no_toc .text-delta }

1. TOC
{:toc}

---

## 요구 사항 {#requirements}

- [rustup](https://rustup.rs/)으로 설치한 **Rust**. 이 프로젝트에서 사용하는 버전(`rust-toolchain.toml`에서 지정)은 처음 빌드할 때 자동으로 설치됩니다
- "C++를 사용한 데스크톱 개발" 워크로드가 설치된 **Visual Studio 2022 이상**(또는 Build Tools). C 라이브러리(BTstack, 코덱)를 MSVC로 컴파일하기 때문입니다
- **Git** (서브모듈용)
- `build.ps1` / `build.bat`용 **PowerShell 7** (`pwsh`, `winget install Microsoft.PowerShell`)
- 검사(`tools/check_lang.py`)와 [에뮬레이터 테스트](#emu)용 **Python 3.11 이상**
- **ARM64 빌드**:
  - Visual Studio 구성 요소 "MSVC v143 - VS 2022 C++ ARM64 build tools"
  - x64 PC에서는 "C++ Clang Compiler for Windows"도 필요합니다. rustls의 `ring`이 ARM64 코드를 clang으로 어셈블합니다. `installer/build-release.ps1`이 Visual Studio의 clang을 자동으로 찾습니다.

## 빠른 빌드 {#quick-build}

```bash
git clone --recursive https://github.com/SeiyaFunaokaJP/BlueCaster.git
cd BlueCaster
pwsh ./build.ps1
```

탐색기에서 `build.bat`을 더블클릭해도 됩니다. `build.bat`은 `build.ps1`을 실행하고, 끝나면 키 입력을 기다립니다. `build.bat -Test`처럼 스위치도 그대로 전달됩니다.

`build.ps1`은 먼저 Rust와 서브모듈이 있는지 확인합니다. 그다음 세 프로그램을 `target/release/`에 만듭니다.

| 프로그램 | 역할 |
|:---------|:-----|
| `bluecaster-core.exe` | 상주 코어: Bluetooth, 오디오, 트레이. `bluecaster-core.exe --cli`를 쓰면 창 없이 스트리밍합니다 |
| `bluecaster.exe` | 창 |
| `bluecaster-driver.exe` | WinUSB 드라이버를 할당·복원하는, 관리자 권한으로 실행되는 도우미 |

{: .note }
세 프로그램은 같은 폴더에 두세요.

### 스위치

| 스위치 | 효과 |
|:-------|:-----|
| `-Debug` | 개발 프로필, `target/debug/` |
| `-Test` | [테스트](#tests)의 검사도 실행 |
| `-Decoder` | 디코더 도구도 빌드 |
| `-Emu` | [에뮬레이터 테스트](#emu)도 실행. `-Emu -Codecs sbc,ldac`는 지정한 코덱만 테스트 |
| `-Release -Arch x64` 또는 `-Release -Arch arm64` | 릴리스 스크립트만 실행. [릴리스 패키지](#release-packages) 참고 |

**스크립트 없이 빌드하려면** (`build.ps1`이 실행하는 명령):

```bash
cargo build --release -p bluecaster-core-exe -p bluecaster-driver -p bluecaster-ui
```

## `--recursive` 없이 이미 클론한 경우

```bash
git submodule update --init --recursive
```

- pull로 라이브러리가 업데이트된 뒤에도 다시 실행하세요.
- `extern/`의 라이브러리가 `extern/versions.txt`에 적힌 커밋과 다르면 빌드가 멈춥니다. 그래도 다른 버전으로 빌드하는 방법은 오류 메시지에 나옵니다.

## 프로젝트 구조 {#project-structure}

```
BlueCaster/
├── app/
│   ├── src/
│   │   ├── core/           bluecaster-core.exe: resident core, tray, IPC server, --cli
│   │   ├── ui/             bluecaster.exe: the window and the tray flyout (GPUI)
│   │   ├── driver/         bluecaster-driver.exe: WinUSB assign / restore (elevated)
│   │   └── crates/         Libraries: btstack-sys, hci-transport, bt-host, codec, the codec -sys crates,
│   │                       pipeline, audio-capture, win-sys, core (bluecaster-core), ipc, le-audio, lc3-sys,
│   │                       aptx-adaptive (aptX Adaptive encoder), ui-model and ui-host (the window's logic)
│   ├── lang/               Localization (en.json is the source; tools/check_lang.py checks the others)
│   └── resources/          Icon and manifest
├── Cargo.toml              Cargo workspace
├── installer/              Release script, Inno Setup script, updater notes (installer/README.md)
├── compat/                 MSVC compatibility headers for the AOSP code
├── docs/                   Documentation (this site)
├── extern/                 Third-party C libraries (git submodules)
│   ├── btstack/            BTstack Bluetooth stack
│   ├── libldac/            AOSP LDAC encoder
│   ├── libopenaptx/        aptX / aptX HD / aptX LL encoder
│   ├── fdk-aac/            Fraunhofer AAC encoder
│   ├── lhdcv5-enc/         LHDC V5 encoder
│   ├── opus/               libopus (Opus encoder)
│   └── ssc-enc/            SSC encoder (Samsung Scalable Codec)
└── tools/
    ├── a2dp_decode/        bluecaster_decode: checks / decodes the media stream in an HCI capture (.pklg)
    ├── emu/                End-to-end test against a virtual Bluetooth sink (Python)
    └── linux_sink/         bluecaster_sink: measuring A2DP receiver on Linux (Python, Bumble)
```

## 테스트 {#tests}

```bash
cargo fmt --all --check
cargo test --workspace
cargo clippy --workspace --all-targets -- -D warnings
python tools/check_lang.py
```

`cargo test --workspace`는 창도 테스트합니다. 각 화면의 규칙, 번역, 서식은 `ui-model`에 있어 창 없이 테스트할 수 있습니다.

### 코어나 어댑터 없이 화면 확인하기

다음 환경 변수를 지정하고 `bluecaster.exe`를 실행하세요.

| 변수 | 효과 |
|:-----|:-----|
| `BLUECASTER_UI_DEMO` | 코어 상태의 스냅샷이 담긴 JSON 파일 경로. 파일 형식은 `app/src/ui/src/demo.rs`에 설명되어 있습니다 |
| `BLUECASTER_UI_ROUTE` | 특정 화면을 엽니다 |
| `BLUECASTER_UI_SIZE` | 창 크기를 정합니다 |

## 릴리스 패키지 {#release-packages}

```powershell
pwsh installer/build-release.ps1 -Arch x64
```

위 명령은 다음 파일을 `target/dist`에 만듭니다.

- 설치 프로그램(`BlueCaster-<version>-win64-setup.exe`)
- 포터블 zip
- 심볼 zip(충돌 덤프용 `.pdb` 파일)
- 업데이터 매니페스트

**필요 조건**: Inno Setup 7.1.0(`winget install JRSoftware.InnoSetup.7 --version 7.1.0`).

앱 내 업데이트 서명 등 자세한 내용은 `installer/README.md`를 참고하세요.

## 하드웨어 없이 테스트 (tools/emu) {#emu}

`tools/emu`는 어댑터나 헤드폰 없이 같은 PC의 가상 Bluetooth 싱크로 BlueCaster의 모든 코덱을 스트리밍합니다.

- Windows에서만 실행됩니다.
- **Python 3.11 이상**이 필요합니다.
- 디코더 도구용 **CMake**(Visual Studio에 포함)가 필요합니다.

```bash
python tools/emu/setup_env.py                       # once: creates tools/emu/.venv with pinned packages
cmake -S tools/a2dp_decode -B build/a2dp_decode     # once: the decoder tool
cmake --build build/a2dp_decode --config Release
cargo build --release -p bluecaster-core-exe
python tools/emu/run_test.py                        # every codec and negotiation case
python tools/emu/run_test.py --jobs 8               # same, but 8 cases at a time
```

### 작동 방식

1. `emu_sink.py`는 프로세스 내부 링크로 이어진 [Bumble](https://github.com/google/bumble) 가상 컨트롤러 두 개를 실행합니다.
   - BlueCaster는 그중 하나에 TCP(`127.0.0.1`)를 통한 H4로 연결합니다.
   - 다른 하나는 Bumble A2DP 싱크가 사용하며, 이 싱크가 HCI 트래픽을 기록합니다.
   - 싱크는 SBC(SBC XQ 가능), AAC, aptX, aptX HD, aptX LL, LDAC, LHDC V5, FastStream, Opus, Opus 05, aptX Adaptive, SSC를 제공합니다.
2. `run_test.py`는 각 코덱에 대해 개발용 옵션과 함께 `bluecaster-core.exe --cli`를 실행합니다.
   - `--hci-tcp`: WinUSB 대신 가상 컨트롤러
   - `--test-tone`: 시스템 오디오 대신 왼쪽 1 kHz / 오른쪽 1.5 kHz
   - `--duration`
   - `--hci-capture`
   - 환경 변수 `BLUECASTER_CONFIG_DIR`로 BlueCaster가 별도의 설정 폴더를 씁니다. 그래서 가상 싱크와 페어링해도 실제 링크 키는 바뀌지 않습니다.
3. 그런 다음 `bluecaster_decode`가 두 HCI 캡처를 검사합니다(싱크 측은 `--received` 사용).

### 코덱 통과 조건

다음 조건을 모두 충족하면 코덱이 통과합니다.

- 요청한 코덱으로 협상됨
- `bluecaster_decode`가 전송 측과 수신 측 모두에서 문제를 찾지 못함
- BlueCaster가 보낸 미디어 패킷과 프레임을 싱크가 모두 받았고, 요청한 오디오 길이의 90% 이상이 전송됨
- 양쪽에서 디코딩한 오디오가 똑같고 테스트 톤과 일치함(오픈 소스 디코더가 없는 LDAC, LHDC V5, aptX Adaptive는 제외)

### 옵션

| 옵션 | 설명 |
|:-----|:-----|
| `--codecs sbc aac ...` | 지정한 코덱(`sbc sbcxq aac aptx aptxhd aptxll ldac lhdcv5 faststream opus opus05`)이나 협상 케이스(샘플링 속도, 낮은 비트풀, SBC 프레임 구성, aptX Adaptive, SSC, ...; `-h`로 목록 표시)만 테스트. 기본값: 전체 |
| `--le-audio [case ...]` | 코덱 대신 LE Audio 케이스를 실행 (기본값: 전체) |
| `--auracast [case ...]` | 코덱 대신 Auracast 케이스를 실행 (기본값: 전체) |
| `--scan [case ...]` | 코덱 대신 장치 검색 케이스를 실행 (`eir`, `name-request`) |
| `--link [case ...]` | 코덱 대신 링크 케이스를 실행 (`disconnect`, `device-link`, `device-a2dp`, `device-stream`, `restart-on-link`) |
| `--duration <s>` | 코덱당 스트리밍 시간(초) (기본값 5) |
| `--max-packet <bytes>` | BlueCaster에 전달 (최대 미디어 패킷 크기, [사용법](usage) 참고) |
| `--bluecaster <exe>` | 테스트할 코어 (기본값 `target/release/bluecaster-core.exe`) |
| `--decoder <exe>` | 디코더 도구 (기본값 `<build-dir>/a2dp_decode/<config>/bluecaster_decode.exe`) |
| `--build-dir <dir>`, `--config <cfg>` | 디코더 도구를 빌드한 위치 (기본값 `build`, `Release`) |
| `--base-port <port>` | 첫 TCP 포트 (기본값 9101. LE Audio 케이스는 +100 사용). 여러 테스트를 동시에 실행하려면 바꾸세요 |
| `--out <dir>` | 출력 폴더 (기본값 `tools/emu/out`) |

### 결과

- 각 코덱의 `tools/emu/out/<codec>/`에는 캡처(`bluecaster.pklg`, `sink.pklg`), 로그, `bluecaster_decode` 보고서, 디코딩된 WAV 파일이 저장됩니다.
- 모든 코덱이 통과하면 종료 코드는 0입니다.

{: .note }
가상 링크에는 무선 구간이 없습니다. 이 테스트는 인코딩, 패킷화, AVDTP / L2CAP 시그널링, 독립적인 Bluetooth 스택(Bumble)과의 상호 운용성을 확인합니다. 무선 환경, 실제 하드웨어에서의 타이밍, 실제 헤드폰의 재생 상태는 확인하지 못합니다.

Bumble 패키지는 테스트 도구일 뿐 BlueCaster에 포함되지 않습니다(THIRD_PARTY_LICENSES.md 참고).

### Linux 수신기 (emu_vhci.py)

`emu_vhci.py`는 Linux Bluetooth 스택에서 같은 역할을 합니다.

- Linux에서 `emu_vhci.py`가 `/dev/vhci`로 BlueZ에 가상 어댑터를 연결합니다.
- 그러면 측정용 수신기 `tools/linux_sink`가 이 어댑터를 실제 어댑터처럼 사용합니다.
- 이렇게 하드웨어 없이 수신기를 테스트할 수 있습니다. 미디어 패킷을 일부러 잃거나 늦출 수도 있습니다(`--drop`, `--stall`).
- `tools/linux_sink/README.md`를 참고하세요.

## 종속성 {#dependencies}

- C 라이브러리는 git 서브모듈로 가져옵니다.
- Rust 크레이트는 Cargo가 내려받습니다. 버전은 `Cargo.lock`에 고정되어 있고, 라이선스는 `cargo deny check`로 검사합니다.

| 라이브러리 | 방식 | 고정 버전 | 라이선스 |
|:-----------|:-----|:----------|:---------|
| BTstack | git submodule | v1.8.3-39-g9edb5d82e | BTstack License (비상업적 조항이 있는 BSD-3-Clause 형식) |
| Bluedroid SBC codec | 인코더는 Rust로 포팅, 디코더(테스트, 도구)는 BTstack에 포함된 사본 사용 | BTstack과 동일 | Apache-2.0 |
| rijndael | BTstack에 포함 (`3rd-party/rijndael`) | BTstack과 동일 | Public domain |
| liblc3 (lc3-google) | BTstack에 포함 (`3rd-party/lc3-google`) | BTstack과 동일 | Apache-2.0 |
| micro-ecc | BTstack에 포함 (`3rd-party/micro-ecc`) | BTstack과 동일 | BSD-2-Clause |
| libldac (AOSP) | git submodule | android-15.0.0_r36-4-geeee1a3 | Apache-2.0 |
| libopenaptx | git submodule | 0.2.0 (업데이트 금지) | LGPL-2.1+ |
| fdk-aac | git submodule | v3.0.0 | FDK AAC License |
| LHDC V5 encoder | git submodule | 고정된 버전 | Apache-2.0 |
| libopus | git submodule | v1.6.1 | BSD-3-Clause |
| SSC encoder | git submodule | 고정된 버전 | BSD-3-Clause |
| GPUI, Rust 크레이트 | Cargo | `Cargo.lock` | MIT / Apache-2.0 등 (릴리스의 `licenses/third-party/rust-crates.txt`) |

{: .warning }
BlueCaster 소스 코드 자체는 Apache-2.0 또는 MIT 이중 라이선스입니다. 하지만 BTstack이 링크되므로 직접 빌드한 BlueCaster도 개인적·비상업적 목적으로만 사용하고 재배포할 수 있습니다.

전체 라이선스 정보는 [THIRD_PARTY_LICENSES.md](https://github.com/SeiyaFunaokaJP/BlueCaster/blob/main/THIRD_PARTY_LICENSES.md)를 참고하세요.
