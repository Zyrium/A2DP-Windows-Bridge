---
title: Bauen
layout: default
parent: Startseite
nav_order: 3
---

# Aus dem Quellcode bauen
{: .no_toc }

## Inhalt
{: .no_toc .text-delta }

1. TOC
{:toc}

---

## Voraussetzungen {#requirements}

- **Rust** über [rustup](https://rustup.rs/). Der erste Build installiert die Version, die das Projekt verwendet (festgelegt in `rust-toolchain.toml`).
- **Visual Studio 2022 oder neuer** (oder dessen Build Tools) mit der Workload „Desktopentwicklung mit C++“, da MSVC die C-Bibliotheken (BTstack, die Codecs) kompiliert
- **Git** (für die Submodule)
- **PowerShell 7** (`pwsh`) für `build.ps1` / `build.bat` (`winget install Microsoft.PowerShell`)
- **Python 3.11 oder neuer** für die Prüfungen (`tools/check_lang.py`) und den [Emulatortest](#emu)
- **Für ARM64-Builds**:
  - Die Visual-Studio-Komponente „MSVC v143 - VS 2022 C++ ARM64 build tools“
  - Auf einem x64-PC zusätzlich „C++ Clang Compiler for Windows“. `ring` aus rustls assembliert seinen ARM64-Code mit clang. `installer/build-release.ps1` findet das clang von Visual Studio automatisch.

## Schnellstart {#quick-build}

```bash
git clone --recursive https://github.com/SeiyaFunaokaJP/BlueCaster.git
cd BlueCaster
pwsh ./build.ps1
```

Oder doppelklicken Sie im Explorer auf `build.bat`. `build.bat` führt `build.ps1` aus und wartet am Ende auf einen Tastendruck. `build.bat -Test` reicht Schalter weiter.

`build.ps1` prüft zuerst, ob Rust und die Submodule vorhanden sind. Danach baut das Skript die drei Programme nach `target/release/`:

| Programm | Aufgabe |
|:--------|:-----|
| `bluecaster-core.exe` | Der residente Kern: Bluetooth, Audio, Infobereich. `bluecaster-core.exe --cli` streamt ohne das Fenster |
| `bluecaster.exe` | Das Fenster |
| `bluecaster-driver.exe` | Das Hilfsprogramm mit Administratorrechten, das den WinUSB-Treiber zuweist und wiederherstellt |

{: .note }
Lassen Sie alle drei Programme im selben Ordner.

### Schalter

| Schalter | Wirkung |
|:-------|:-------|
| `-Debug` | Dev-Profil, `target/debug/` |
| `-Test` | Führt zusätzlich die Prüfungen unter [Tests](#tests) aus |
| `-Decoder` | Baut zusätzlich das Decoder-Werkzeug |
| `-Emu` | Führt zusätzlich den [Emulatortest](#emu) aus; `-Emu -Codecs sbc,ldac` testet nur diese Codecs |
| `-Release -Arch x64` oder `-Release -Arch arm64` | Führt nur das Release-Skript aus, siehe [Release-Pakete](#release-packages) |

**Ohne das Skript** (das führt `build.ps1` aus):

```bash
cargo build --release -p bluecaster-core-exe -p bluecaster-driver -p bluecaster-ui
```

## Wenn Sie bereits ohne `--recursive` geklont haben

```bash
git submodule update --init --recursive
```

- Führen Sie den Befehl auch nach einem Pull aus, der eine Bibliothek aktualisiert.
- Der Build bricht ab, wenn eine Bibliothek unter `extern/` nicht auf dem in `extern/versions.txt` eingetragenen Commit steht. Die Fehlermeldung erklärt, wie Sie trotzdem mit einer anderen Version bauen.

## Projektstruktur {#project-structure}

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

## Tests {#tests}

```bash
cargo fmt --all --check
cargo test --workspace
cargo clippy --workspace --all-targets -- -D warnings
python tools/check_lang.py
```

`cargo test --workspace` testet auch das Fenster. `ui-model` enthält die Regeln der Seiten, die Übersetzungen und die Formatierung und braucht zum Ausführen kein Fenster.

### Seiten ohne Kern und ohne Adapter

Starten Sie `bluecaster.exe` mit diesen Umgebungsvariablen:

| Variable | Wirkung |
|:---------|:-------|
| `BLUECASTER_UI_DEMO` | Pfad einer JSON-Datei mit einer Momentaufnahme des Kernzustands. `app/src/ui/src/demo.rs` beschreibt die Datei |
| `BLUECASTER_UI_ROUTE` | Öffnet eine einzelne Seite |
| `BLUECASTER_UI_SIZE` | Legt die Fenstergröße fest |

## Release-Pakete {#release-packages}

```powershell
pwsh installer/build-release.ps1 -Arch x64
```

Das Skript schreibt diese Dateien nach `target/dist`:

- Das Installationsprogramm (`BlueCaster-<version>-win64-setup.exe`)
- Das portable ZIP
- Das Symbol-ZIP (`.pdb`-Dateien, für Absturzabbilder)
- Das Updater-Manifest

**Benötigt** Inno Setup 7.1.0 (`winget install JRSoftware.InnoSetup.7 --version 7.1.0`).

Das Signieren der In-App-Updates und weitere Details beschreibt `installer/README.md`.

## Test ohne Hardware (tools/emu) {#emu}

`tools/emu` streamt jeden Codec von BlueCaster an eine virtuelle Bluetooth-Senke auf demselben PC, ganz ohne Adapter oder Kopfhörer.

- Läuft nur unter Windows.
- Benötigt **Python 3.11 oder neuer**.
- Benötigt **CMake** (in Visual Studio enthalten) für das Decoder-Werkzeug.

```bash
python tools/emu/setup_env.py                       # once: creates tools/emu/.venv with pinned packages
cmake -S tools/a2dp_decode -B build/a2dp_decode     # once: the decoder tool
cmake --build build/a2dp_decode --config Release
cargo build --release -p bluecaster-core-exe
python tools/emu/run_test.py                        # every codec and negotiation case
python tools/emu/run_test.py --jobs 8               # same, but 8 cases at a time
```

### Funktionsweise

1. `emu_sink.py` betreibt zwei virtuelle [Bumble](https://github.com/google/bumble)-Controller, die prozessintern miteinander verbunden sind.
   - BlueCaster verbindet sich mit dem einen Controller als H4 über TCP (`127.0.0.1`).
   - Eine Bumble-A2DP-Senke verwendet den anderen Controller und zeichnet ihren HCI-Verkehr auf.
   - Die Senke bietet SBC (SBC-XQ-fähig), AAC, aptX, aptX HD, aptX LL, LDAC, LHDC V5, FastStream, Opus, Opus 05, aptX Adaptive und SSC an.
2. `run_test.py` führt `bluecaster-core.exe --cli` für jeden Codec mit Entwickleroptionen aus:
   - `--hci-tcp`: virtueller Controller statt WinUSB
   - `--test-tone`: 1 kHz links / 1,5 kHz rechts statt des Systemtons
   - `--duration`
   - `--hci-capture`
   - Die Umgebungsvariable `BLUECASTER_CONFIG_DIR` legt für BlueCaster einen separaten Einstellungsordner fest. So bleiben Ihre echten Link Keys von der Kopplung mit der virtuellen Senke unberührt.
3. Anschließend prüft `bluecaster_decode` beide HCI-Aufzeichnungen (die Seite der Senke mit `--received`).

### Wann ein Codec bestanden hat

Ein Codec gilt als bestanden, wenn alle folgenden Bedingungen erfüllt sind:

- der angeforderte Codec wurde ausgehandelt
- `bluecaster_decode` findet weder auf der Sende- noch auf der Empfangsseite ein Problem
- die Senke hat jedes Medienpaket und jeden Frame empfangen, den BlueCaster gesendet hat, und mindestens 90 % der angeforderten Audiodauer wurden gesendet
- das dekodierte Audio ist auf beiden Seiten identisch und entspricht dem Testton (außer bei LDAC, LHDC V5 und aptX Adaptive, für die es keinen Open-Source-Decoder gibt)

### Optionen

| Option | Beschreibung |
|:-------|:------------|
| `--codecs sbc aac ...` | Nur diese Codecs testen (`sbc sbcxq aac aptx aptxhd aptxll ldac lhdcv5 faststream opus opus05`) oder Aushandlungsfälle (Abtastraten, niedrige Bitpools, SBC-Frame-Aufbauten, aptX Adaptive, SSC, ...; `-h` listet sie auf); Standard: alle |
| `--le-audio [case ...]` | Stattdessen die Fälle für LE Audio ausführen (Standard: alle) |
| `--auracast [case ...]` | Stattdessen die Fälle für Auracast ausführen (Standard: alle) |
| `--scan [case ...]` | Stattdessen die Fälle der Gerätesuche ausführen (`eir`, `name-request`) |
| `--link [case ...]` | Stattdessen die Verbindungsfälle ausführen (`disconnect`, `device-link`, `device-a2dp`, `device-stream`, `restart-on-link`) |
| `--duration <s>` | Sekunden Streaming pro Codec (Standard 5) |
| `--max-packet <bytes>` | Wird an BlueCaster übergeben (maximale Mediapaketgröße, siehe [Verwendung](usage)) |
| `--bluecaster <exe>` | Der zu testende Kern (Standard `target/release/bluecaster-core.exe`) |
| `--decoder <exe>` | Das Decoder-Werkzeug (Standard `<build-dir>/a2dp_decode/<config>/bluecaster_decode.exe`) |
| `--build-dir <dir>`, `--config <cfg>` | Wo das Decoder-Werkzeug gebaut wurde (Standard `build`, `Release`) |
| `--base-port <port>` | Erster TCP-Port (Standard 9101; LE-Audio-Fälle verwenden +100); ändern, um mehrere Tests gleichzeitig auszuführen |
| `--out <dir>` | Ausgabeordner (Standard `tools/emu/out`) |

### Ergebnisse

- Für jeden Codec enthält `tools/emu/out/<codec>/` die Aufzeichnungen (`bluecaster.pklg`, `sink.pklg`), Protokolle, die Berichte von `bluecaster_decode` und die dekodierten WAV-Dateien.
- Haben alle Codecs bestanden, ist der Exit-Code 0.

{: .note }
Die virtuelle Verbindung hat keinen Funk. Der Test prüft Kodierung, Paketierung, AVDTP- / L2CAP-Signalisierung und das Zusammenspiel mit einem unabhängigen Bluetooth-Stack (Bumble). Nicht geprüft werden Funkbedingungen, das Timing auf echter Hardware und die Wiedergabe auf echten Kopfhörern.

Die Bumble-Pakete sind reine Testwerkzeuge und nicht Teil von BlueCaster (siehe THIRD_PARTY_LICENSES.md).

### Linux-Empfänger (emu_vhci.py)

`emu_vhci.py` macht dasselbe für den Bluetooth-Stack von Linux.

- Unter Linux verbindet `emu_vhci.py` über `/dev/vhci` einen virtuellen Adapter mit BlueZ.
- Der Messempfänger `tools/linux_sink` verwendet diesen Adapter dann wie einen echten.
- So lässt sich der Empfänger ohne Hardware testen, wahlweise mit verlorenen oder zurückgehaltenen Medienpaketen (`--drop`, `--stall`).
- Siehe `tools/linux_sink/README.md`.

## Abhängigkeiten {#dependencies}

- Die C-Bibliotheken sind Git-Submodule.
- Die Rust-Crates lädt Cargo herunter. Ihre Versionen sind in `Cargo.lock` festgelegt, und `cargo deny check` prüft ihre Lizenzen.

| Bibliothek | Methode | Feste Version | Lizenz |
|:--------|:-------|:---------------|:--------|
| BTstack | Git-Submodul | v1.8.3-39-g9edb5d82e | BTstack License (BSD-3-Clause-artig mit einer Klausel gegen kommerzielle Nutzung) |
| Bluedroid-SBC-Codec | Encoder nach Rust portiert; der Decoder (Tests, Werkzeuge) aus der Kopie in BTstack | wie in BTstack | Apache-2.0 |
| rijndael | in BTstack enthalten (`3rd-party/rijndael`) | wie in BTstack | Gemeinfrei (Public Domain) |
| liblc3 (lc3-google) | in BTstack enthalten (`3rd-party/lc3-google`) | wie in BTstack | Apache-2.0 |
| micro-ecc | in BTstack enthalten (`3rd-party/micro-ecc`) | wie in BTstack | BSD-2-Clause |
| libldac (AOSP) | Git-Submodul | android-15.0.0_r36-4-geeee1a3 | Apache-2.0 |
| libopenaptx | Git-Submodul | 0.2.0 (nicht aktualisieren) | LGPL-2.1+ |
| fdk-aac | Git-Submodul | v3.0.0 | FDK AAC License |
| LHDC-V5-Encoder | Git-Submodul | wie festgelegt | Apache-2.0 |
| libopus | Git-Submodul | v1.6.1 | BSD-3-Clause |
| SSC-Encoder | Git-Submodul | wie festgelegt | BSD-3-Clause |
| GPUI, Rust-Crates | Cargo | `Cargo.lock` | MIT / Apache-2.0 und weitere (`licenses/third-party/rust-crates.txt` im Release) |

{: .warning }
Da BTstack eingebunden ist, darf jeder BlueCaster-Build, den Sie erstellen, nur für private, nicht kommerzielle Zwecke verwendet und weitergegeben werden. Das gilt, obwohl der Quellcode von BlueCaster selbst wahlweise unter Apache-2.0 oder MIT steht.

Die vollständigen Lizenzangaben finden Sie in [THIRD_PARTY_LICENSES.md](https://github.com/SeiyaFunaokaJP/BlueCaster/blob/main/THIRD_PARTY_LICENSES.md).
