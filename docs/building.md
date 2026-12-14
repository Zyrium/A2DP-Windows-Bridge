---
title: Building
layout: default
nav_order: 4
---

# Building from Source
{: .no_toc }

## Table of contents
{: .no_toc .text-delta }

1. TOC
{:toc}

---

## Requirements

- **Rust** via [rustup](https://rustup.rs/). The first build installs the version this project uses (set in `rust-toolchain.toml`).
- **Visual Studio 2022 or later** (or its Build Tools) with the "Desktop development with C++" workload, because MSVC compiles the C libraries (BTstack, the codecs)
- **Git** (for the submodules)
- **PowerShell 7** (`pwsh`) for `build.ps1` / `build.bat` (`winget install Microsoft.PowerShell`)
- **Python 3.11 or later** for the checks (`tools/check_lang.py`) and the [emulator test](#emu)
- **For ARM64 builds**:
  - The Visual Studio component "MSVC v143 - VS 2022 C++ ARM64 build tools"
  - On an x64 PC, also "C++ Clang Compiler for Windows". rustls' `ring` assembles its ARM64 code with clang; `installer/build-release.ps1` finds Visual Studio's clang automatically.

## Quick Build

```bash
git clone --recursive https://github.com/SeiyaFunaokaJP/BlueCaster.git
cd BlueCaster
pwsh ./build.ps1
```

Or double-click `build.bat` in Explorer. `build.bat` runs `build.ps1` and waits for a key press at the end. `build.bat -Test` passes switches through.

`build.ps1` first checks that Rust and the submodules are present. Then the script builds the three programs into `target/release/`:

| Program | Role |
|:--------|:-----|
| `bluecaster-core.exe` | The resident core: Bluetooth, audio, tray. `bluecaster-core.exe --cli` streams without the window |
| `bluecaster.exe` | The window |
| `bluecaster-driver.exe` | The elevated helper that assigns / restores the WinUSB driver |

{: .note }
Keep all three programs in the same folder.

### Switches

| Switch | Effect |
|:-------|:-------|
| `-Debug` | Dev profile, `target/debug/` |
| `-Test` | Also runs the checks under [Tests](#tests) |
| `-Decoder` | Also builds the decoder tool |
| `-Emu` | Also runs the [emulator test](#emu); `-Emu -Codecs sbc,ldac` tests only these codecs |
| `-Release -Arch x64` or `-Release -Arch arm64` | Runs only the release script, see [Release Packages](#release-packages) |

**Without the script** (what `build.ps1` runs):

```bash
cargo build --release -p bluecaster-core-exe -p bluecaster-driver -p bluecaster-ui
```

## If You Already Cloned Without `--recursive`

```bash
git submodule update --init --recursive
```

- Run the command again after a pull that updates a library.
- The build stops when a library under `extern/` is not at the commit listed in `extern/versions.txt`. The error message explains how to build another version anyway.

## Project Structure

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

## Tests

```bash
cargo fmt --all --check
cargo test --workspace
cargo clippy --workspace --all-targets -- -D warnings
python tools/check_lang.py
```

`cargo test --workspace` also tests the window. `ui-model` holds the screens' rules, the translations and the formatting, and needs no window to run.

### Screens without a core or an adapter

Start `bluecaster.exe` with these environment variables:

| Variable | Effect |
|:---------|:-------|
| `BLUECASTER_UI_DEMO` | Path of a JSON file with a snapshot of the core's state. `app/src/ui/src/demo.rs` describes the file |
| `BLUECASTER_UI_ROUTE` | Opens one screen |
| `BLUECASTER_UI_SIZE` | Sets the window size |

## Release Packages

```powershell
pwsh installer/build-release.ps1 -Arch x64
```

The script writes these files to `target/dist`:

- The installer (`BlueCaster-<version>-win64-setup.exe`)
- The portable zip
- The symbols zip (`.pdb` files, for crash dumps)
- The updater manifest

**Requires** Inno Setup 7.1.0 (`winget install JRSoftware.InnoSetup.7 --version 7.1.0`).

`installer/README.md` covers signing the in-app updates and other details.

## Testing Without Hardware (tools/emu) {#emu}

`tools/emu` streams every codec from BlueCaster to a virtual Bluetooth sink on the same PC, with no adapter or headphones.

- Runs on Windows only.
- Needs **Python 3.11 or later**.
- Needs **CMake** (bundled with Visual Studio) for the decoder tool.

```bash
python tools/emu/setup_env.py                       # once: creates tools/emu/.venv with pinned packages
cmake -S tools/a2dp_decode -B build/a2dp_decode     # once: the decoder tool
cmake --build build/a2dp_decode --config Release
cargo build --release -p bluecaster-core-exe
python tools/emu/run_test.py                        # every codec and negotiation case
python tools/emu/run_test.py --jobs 8               # same, but 8 cases at a time
```

### How it works

1. `emu_sink.py` runs two [Bumble](https://github.com/google/bumble) virtual controllers on an in-process link.
   - BlueCaster connects to one controller as H4 over TCP (`127.0.0.1`).
   - A Bumble A2DP sink uses the other controller and records its HCI traffic.
   - The sink offers SBC (SBC XQ capable), AAC, aptX, aptX HD, aptX LL, LDAC, LHDC V5, FastStream, Opus, Opus 05, aptX Adaptive and SSC.
2. `run_test.py` runs `bluecaster-core.exe --cli` for each codec with development options:
   - `--hci-tcp`: virtual controller instead of WinUSB
   - `--test-tone`: 1 kHz left / 1.5 kHz right instead of system audio
   - `--duration`
   - `--hci-capture`
   - The environment variable `BLUECASTER_CONFIG_DIR` points BlueCaster at a separate settings folder, so pairing with the virtual sink never touches your real link keys.
3. `bluecaster_decode` then checks both HCI captures (the sink side with `--received`).

### When a codec passes

A codec passes when all of these hold:

- the requested codec was negotiated
- `bluecaster_decode` finds no problem on the sent side or the received side
- the sink received every media packet and frame BlueCaster sent, and at least 90% of the requested audio duration was sent
- the decoded audio is identical on both sides and matches the test tone (except LDAC, LHDC V5 and aptX Adaptive, which have no open-source decoder)

### Options

| Option | Description |
|:-------|:------------|
| `--codecs sbc aac ...` | Test only these codecs (`sbc sbcxq aac aptx aptxhd aptxll ldac lhdcv5 faststream opus opus05`) or negotiation cases (sample rates, low bitpools, SBC frame setups, aptX Adaptive, SSC, ...; `-h` lists them); default: all |
| `--le-audio [case ...]` | Run the LE Audio cases instead (default: all of them) |
| `--auracast [case ...]` | Run the Auracast cases instead (default: all of them) |
| `--scan [case ...]` | Run the device scan cases instead (`eir`, `name-request`) |
| `--sink [case ...]` | Run the A2DP sink tool cases instead: a simulated phone replays each codec's stream to BlueCaster, plus volume, a stream to headphones at the same time, and BlueCaster to BlueCaster |
| `--link [case ...]` | Run the link cases instead (`disconnect`, `device-link`, `device-a2dp`, `device-stream`, `restart-on-link`) |
| `--duration <s>` | Seconds of streaming per codec (default 5) |
| `--max-packet <bytes>` | Passed to BlueCaster (max media packet size, see [Usage](usage)) |
| `--bluecaster <exe>` | The core to test (default `target/release/bluecaster-core.exe`) |
| `--decoder <exe>` | The decoder tool (default `<build-dir>/a2dp_decode/<config>/bluecaster_decode.exe`) |
| `--build-dir <dir>`, `--config <cfg>` | Where the decoder tool was built (default `build`, `Release`) |
| `--base-port <port>` | First TCP port (default 9101; LE Audio cases use +100); change it to run several tests at once |
| `--out <dir>` | Output folder (default `tools/emu/out`) |

### Results

- For each codec, `tools/emu/out/<codec>/` holds the captures (`bluecaster.pklg`, `sink.pklg`), logs, the `bluecaster_decode` reports and the decoded WAV files.
- The exit code is 0 when every codec passed.

{: .note }
The virtual link has no radio. The test checks encoding, packetization, AVDTP / L2CAP signaling and interoperability with an independent Bluetooth stack (Bumble). It does not check radio conditions, timing on real hardware or how real headphones play the audio.

The Bumble packages are test tooling only and are not part of BlueCaster (see THIRD_PARTY_LICENSES.md).

### Linux receiver (emu_vhci.py)

`emu_vhci.py` does the same for the Linux Bluetooth stack.

- On Linux, `emu_vhci.py` attaches a virtual adapter to BlueZ through `/dev/vhci`.
- The measuring receiver `tools/linux_sink` then uses that adapter like a real one.
- This tests the receiver without hardware, optionally with lost or held-back media packets (`--drop`, `--stall`).
- See `tools/linux_sink/README.md`.

## Dependencies

- The C libraries are git submodules.
- Cargo fetches the Rust crates. Their versions are pinned in `Cargo.lock`, and `cargo deny check` checks their licenses.

| Library | Method | Pinned version | License |
|:--------|:-------|:---------------|:--------|
| BTstack | git submodule | v1.8.3-39-g9edb5d82e | BTstack License (BSD-3-Clause-style with a non-commercial clause) |
| Bluedroid SBC codec | encoder ported to Rust; the decoder (tests, tools) from BTstack's copy | as in BTstack | Apache-2.0 |
| rijndael | bundled in BTstack (`3rd-party/rijndael`) | as in BTstack | Public domain |
| liblc3 (lc3-google) | bundled in BTstack (`3rd-party/lc3-google`) | as in BTstack | Apache-2.0 |
| micro-ecc | bundled in BTstack (`3rd-party/micro-ecc`) | as in BTstack | BSD-2-Clause |
| libldac (AOSP) | git submodule | android-15.0.0_r36-4-geeee1a3 | Apache-2.0 |
| libopenaptx | git submodule | 0.2.0 (do not update) | LGPL-2.1+ |
| fdk-aac | git submodule | v3.0.0 | FDK AAC License |
| LHDC V5 encoder | git submodule | as pinned | Apache-2.0 |
| libopus | git submodule | v1.6.1 | BSD-3-Clause |
| SSC encoder | git submodule | as pinned | BSD-3-Clause |
| GPUI, Rust crates | Cargo | `Cargo.lock` | MIT / Apache-2.0 and others (`licenses/third-party/rust-crates.txt` in the release) |

{: .warning }
Because BTstack is linked in, any BlueCaster you build may only be used and redistributed for personal, non-commercial purposes, even though the BlueCaster source code itself is dual-licensed under Apache-2.0 or MIT.

See [THIRD_PARTY_LICENSES.md](https://github.com/SeiyaFunaokaJP/BlueCaster/blob/main/THIRD_PARTY_LICENSES.md) for full license details.
