---
title: Сборка
layout: default
parent: Главная
nav_order: 3
---

# Сборка из исходного кода
{: .no_toc }

## Содержание
{: .no_toc .text-delta }

1. TOC
{:toc}

---

## Требования {#requirements}

- **Rust** через [rustup](https://rustup.rs/). При первой сборке автоматически устанавливается версия, которую использует проект (задана в `rust-toolchain.toml`).
- **Visual Studio 2022 или новее** (или её Build Tools) с рабочей нагрузкой «Разработка классических приложений на C++»: MSVC компилирует библиотеки на C (BTstack, кодеки)
- **Git** (для подмодулей)
- **PowerShell 7** (`pwsh`) для `build.ps1` / `build.bat` (`winget install Microsoft.PowerShell`)
- **Python 3.11 или новее** для проверок (`tools/check_lang.py`) и [теста с эмулятором](#emu)
- **Для сборки под ARM64**:
  - компонент Visual Studio «MSVC v143 - VS 2022 C++ ARM64 build tools»;
  - на компьютере x64 также «C++ Clang Compiler for Windows». `ring` из rustls собирает свой код ARM64 с помощью clang; `installer/build-release.ps1` сам находит clang из Visual Studio;

## Быстрая сборка {#quick-build}

```bash
git clone --recursive https://github.com/SeiyaFunaokaJP/BlueCaster.git
cd BlueCaster
pwsh ./build.ps1
```

Или дважды щёлкните `build.bat` в проводнике. `build.bat` запускает `build.ps1` и в конце ждёт нажатия клавиши. Параметры передаются дальше, например `build.bat -Test`.

Сначала `build.ps1` проверяет, что Rust и подмодули на месте. Затем скрипт собирает три программы в `target/release/`:

| Программа | Назначение |
|:--------|:-----|
| `bluecaster-core.exe` | Фоновое ядро: Bluetooth, звук, область уведомлений. `bluecaster-core.exe --cli` передаёт звук без окна |
| `bluecaster.exe` | Окно |
| `bluecaster-driver.exe` | Вспомогательная программа с правами администратора, которая назначает и восстанавливает драйвер WinUSB |

{: .note }
Все три программы должны лежать в одной папке.

### Параметры

| Параметр | Действие |
|:-------|:-------|
| `-Debug` | Профиль dev, `target/debug/` |
| `-Test` | Дополнительно запускает проверки из раздела [Тесты](#tests) |
| `-Decoder` | Дополнительно собирает инструмент декодирования |
| `-Emu` | Дополнительно запускает [тест с эмулятором](#emu); `-Emu -Codecs sbc,ldac` проверяет только эти кодеки |
| `-Release -Arch x64` или `-Release -Arch arm64` | Запускает только скрипт выпуска, см. [Пакеты выпуска](#release-packages) |

**Без скрипта** (то, что запускает `build.ps1`):

```bash
cargo build --release -p bluecaster-core-exe -p bluecaster-driver -p bluecaster-ui
```

## Если вы уже клонировали без `--recursive`

```bash
git submodule update --init --recursive
```

- Запускайте эту команду снова после каждого pull, который обновляет библиотеку.
- Если библиотека в `extern/` не на том коммите, что указан в `extern/versions.txt`, сборка останавливается. В сообщении об ошибке сказано, как всё же собрать с другой версией.

## Структура проекта {#project-structure}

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

## Тесты {#tests}

```bash
cargo fmt --all --check
cargo test --workspace
cargo clippy --workspace --all-targets -- -D warnings
python tools/check_lang.py
```

`cargo test --workspace` проверяет и окно. `ui-model` содержит правила экранов, переводы и форматирование, и для его тестов окно не нужно.

### Экраны без ядра и адаптера

Запустите `bluecaster.exe` с такими переменными среды:

| Переменная | Действие |
|:---------|:-------|
| `BLUECASTER_UI_DEMO` | Путь к JSON-файлу со снимком состояния ядра. Формат файла описан в `app/src/ui/src/demo.rs` |
| `BLUECASTER_UI_ROUTE` | Открывает один экран |
| `BLUECASTER_UI_SIZE` | Задаёт размер окна |

## Пакеты выпуска {#release-packages}

```powershell
pwsh installer/build-release.ps1 -Arch x64
```

Скрипт создаёт в `target/dist` такие файлы:

- установщик (`BlueCaster-<version>-win64-setup.exe`);
- портативный ZIP-архив;
- ZIP-архив символов (файлы `.pdb`, для дампов сбоев);
- манифест обновлений.

**Требуется** Inno Setup 7.1.0 (`winget install JRSoftware.InnoSetup.7 --version 7.1.0`).

Подпись обновлений внутри приложения и остальные подробности описаны в `installer/README.md`.

## Тестирование без оборудования (tools/emu) {#emu}

`tools/emu` передаёт звук из BlueCaster всеми кодеками на виртуальный приёмник Bluetooth на том же компьютере, без адаптера и наушников.

- Работает только в Windows.
- Нужен **Python 3.11 или новее**.
- Для инструмента декодирования нужен **CMake** (входит в Visual Studio).

```bash
python tools/emu/setup_env.py                       # once: creates tools/emu/.venv with pinned packages
cmake -S tools/a2dp_decode -B build/a2dp_decode     # once: the decoder tool
cmake --build build/a2dp_decode --config Release
cargo build --release -p bluecaster-core-exe
python tools/emu/run_test.py                        # every codec and negotiation case
python tools/emu/run_test.py --jobs 8               # same, but 8 cases at a time
```

### Как это работает

1. `emu_sink.py` запускает два виртуальных контроллера [Bumble](https://github.com/google/bumble), связанных внутри одного процесса.
   - BlueCaster подключается к одному контроллеру как H4 через TCP (`127.0.0.1`).
   - Другой контроллер использует приёмник A2DP на Bumble, который записывает свой трафик HCI.
   - Приёмник предлагает SBC (с поддержкой SBC XQ), AAC, aptX, aptX HD, aptX LL, LDAC, LHDC V5, FastStream, Opus, Opus 05, aptX Adaptive и SSC.
2. `run_test.py` запускает `bluecaster-core.exe --cli` для каждого кодека с параметрами для разработки:
   - `--hci-tcp`: виртуальный контроллер вместо WinUSB;
   - `--test-tone`: 1 kHz слева / 1,5 kHz справа вместо системного звука;
   - `--duration`;
   - `--hci-capture`;
   - переменная среды `BLUECASTER_CONFIG_DIR` указывает BlueCaster отдельную папку настроек, поэтому сопряжение с виртуальным приёмником не затрагивает ваши настоящие ключи связи.
3. Затем `bluecaster_decode` проверяет обе записи HCI (сторону приёмника — с `--received`).

### Когда кодек проходит тест

Кодек проходит тест, если выполнены все условия:

- согласован запрошенный кодек;
- `bluecaster_decode` не находит проблем ни на передающей, ни на принимающей стороне;
- приёмник получил все медиапакеты и кадры, отправленные BlueCaster, и отправлено не менее 90% запрошенной длительности звука;
- декодированный звук одинаков на обеих сторонах и совпадает с тестовым сигналом (кроме LDAC, LHDC V5 и aptX Adaptive, для которых нет декодера с открытым исходным кодом).

### Параметры теста

| Параметр | Описание |
|:-------|:------------|
| `--codecs sbc aac ...` | Проверять только эти кодеки (`sbc sbcxq aac aptx aptxhd aptxll ldac lhdcv5 faststream opus opus05`) или случаи согласования (частоты дискретизации, низкие bitpool, конфигурации кадров SBC, aptX Adaptive, SSC, ...; `-h` выводит их список); по умолчанию: все |
| `--le-audio [case ...]` | Вместо этого выполнить случаи LE Audio (по умолчанию: все) |
| `--auracast [case ...]` | Вместо этого выполнить случаи Auracast (по умолчанию: все) |
| `--scan [case ...]` | Вместо этого выполнить случаи поиска устройств (`eir`, `name-request`) |
| `--link [case ...]` | Вместо этого выполнить случаи соединения (`disconnect`, `device-link`, `device-a2dp`, `device-stream`, `restart-on-link`) |
| `--duration <s>` | Длительность передачи на кодек в секундах (по умолчанию 5) |
| `--max-packet <bytes>` | Передаётся в BlueCaster (максимальный размер медиапакета, см. [Использование](usage)) |
| `--bluecaster <exe>` | Проверяемое ядро (по умолчанию `target/release/bluecaster-core.exe`) |
| `--decoder <exe>` | Инструмент декодирования (по умолчанию `<build-dir>/a2dp_decode/<config>/bluecaster_decode.exe`) |
| `--build-dir <dir>`, `--config <cfg>` | Где собран инструмент декодирования (по умолчанию `build`, `Release`) |
| `--base-port <port>` | Первый порт TCP (по умолчанию 9101; случаи LE Audio используют +100). Измените его, чтобы запускать несколько тестов одновременно |
| `--out <dir>` | Папка результатов (по умолчанию `tools/emu/out`) |

### Результаты

- Для каждого кодека в `tools/emu/out/<codec>/` лежат записи (`bluecaster.pklg`, `sink.pklg`), журналы, отчёты `bluecaster_decode` и декодированные файлы WAV.
- Код выхода равен 0, если все кодеки прошли тест.

{: .note }
В виртуальном соединении нет радиоканала. Тест проверяет кодирование, упаковку в пакеты, сигнализацию AVDTP / L2CAP и совместимость с независимым стеком Bluetooth (Bumble). Условия радиосвязи, тайминги на реальном оборудовании и воспроизведение на настоящих наушниках он не проверяет.

Пакеты Bumble нужны только для тестов и не входят в BlueCaster (см. THIRD_PARTY_LICENSES.md).

### Приёмник в Linux (emu_vhci.py)

`emu_vhci.py` делает то же самое для стека Bluetooth в Linux.

- В Linux `emu_vhci.py` подключает к BlueZ виртуальный адаптер через `/dev/vhci`.
- Затем измерительный приёмник `tools/linux_sink` использует этот адаптер как настоящий.
- Так приёмник можно проверить без оборудования, при желании с потерянными или задержанными медиапакетами (`--drop`, `--stall`).
- См. `tools/linux_sink/README.md`.

## Зависимости {#dependencies}

- Библиотеки на C подключены как подмодули git.
- Крейты Rust загружает Cargo. Их версии зафиксированы в `Cargo.lock`, а `cargo deny check` проверяет их лицензии.

| Библиотека | Способ | Зафиксированная версия | Лицензия |
|:--------|:-------|:---------------|:--------|
| BTstack | подмодуль git | v1.8.3-39-g9edb5d82e | BTstack License (в духе BSD-3-Clause с условием о некоммерческом использовании) |
| Кодек SBC из Bluedroid | кодировщик перенесён на Rust; декодер (тесты, инструменты) — из копии в BTstack | как в BTstack | Apache-2.0 |
| rijndael | входит в BTstack (`3rd-party/rijndael`) | как в BTstack | Общественное достояние (Public Domain) |
| liblc3 (lc3-google) | входит в BTstack (`3rd-party/lc3-google`) | как в BTstack | Apache-2.0 |
| micro-ecc | входит в BTstack (`3rd-party/micro-ecc`) | как в BTstack | BSD-2-Clause |
| libldac (AOSP) | подмодуль git | android-15.0.0_r36-4-geeee1a3 | Apache-2.0 |
| libopenaptx | подмодуль git | 0.2.0 (не обновлять) | LGPL-2.1+ |
| fdk-aac | подмодуль git | v3.0.0 | FDK AAC License |
| Кодировщик LHDC V5 | подмодуль git | как зафиксировано | Apache-2.0 |
| libopus | подмодуль git | v1.6.1 | BSD-3-Clause |
| Кодировщик SSC | подмодуль git | как зафиксировано | BSD-3-Clause |
| GPUI, крейты Rust | Cargo | `Cargo.lock` | MIT / Apache-2.0 и другие (`licenses/third-party/rust-crates.txt` в выпуске) |

{: .warning }
BTstack компонуется в программу, поэтому любую собранную вами копию BlueCaster можно использовать и распространять только в личных некоммерческих целях. Это так, хотя сам исходный код BlueCaster распространяется по двойной лицензии Apache-2.0 или MIT.

Полные сведения о лицензиях см. в [THIRD_PARTY_LICENSES.md](https://github.com/SeiyaFunaokaJP/BlueCaster/blob/main/THIRD_PARTY_LICENSES.md).
