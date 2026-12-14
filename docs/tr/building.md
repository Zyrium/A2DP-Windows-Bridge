---
title: Derleme
layout: default
parent: Ana sayfa
nav_order: 3
---

# Kaynak koddan derleme
{: .no_toc }

## İçindekiler
{: .no_toc .text-delta }

1. TOC
{:toc}

---

## Gereksinimler {#requirements}

- [rustup](https://rustup.rs/) ile kurulan **Rust**. Projenin kullandığı sürüm (`rust-toolchain.toml` dosyasında belirtilen) ilk derlemede otomatik olarak kurulur.
- "C++ ile masaüstü geliştirme" iş yükünü içeren **Visual Studio 2022 veya üzeri** (ya da Build Tools). C kitaplıklarını (BTstack, codec'ler) MSVC derler
- **Git** (alt modüller için)
- `build.ps1` / `build.bat` için **PowerShell 7** (`pwsh`) (`winget install Microsoft.PowerShell`)
- Denetimler (`tools/check_lang.py`) ve [öykünücü testi](#emu) için **Python 3.11 veya üzeri**
- **ARM64 derlemeleri için**:
  - "MSVC v143 - VS 2022 C++ ARM64 build tools" Visual Studio bileşeni
  - x64 bilgisayarda ayrıca "C++ Clang Compiler for Windows". rustls'in kullandığı `ring`, ARM64 kodunu clang ile derler. `installer/build-release.ps1`, Visual Studio'nun clang'ını otomatik olarak bulur.

## Hızlı derleme {#quick-build}

```bash
git clone --recursive https://github.com/SeiyaFunaokaJP/BlueCaster.git
cd BlueCaster
pwsh ./build.ps1
```

Ya da Dosya Gezgini'nde `build.bat` dosyasına çift tıklayın. `build.bat`, `build.ps1` betiğini çalıştırır ve sonunda bir tuşa basılmasını bekler. Anahtarlar betiğe aktarılır, örneğin `build.bat -Test`.

`build.ps1` önce Rust'ın ve alt modüllerin mevcut olduğunu denetler. Ardından betik üç programı `target/release/` klasörüne derler:

| Program | Görevi |
|:--------|:-----|
| `bluecaster-core.exe` | Arka planda çalışan çekirdek: Bluetooth, ses, bildirim alanı. `bluecaster-core.exe --cli` pencere olmadan akış yapar |
| `bluecaster.exe` | Pencere |
| `bluecaster-driver.exe` | WinUSB sürücüsünü atayan ve geri yükleyen, yönetici haklarıyla çalışan yardımcı program |

{: .note }
Üç programı da aynı klasörde tutun.

### Anahtarlar

| Anahtar | Etkisi |
|:-------|:-------|
| `-Debug` | Dev profili, `target/debug/` |
| `-Test` | Ayrıca [Testler](#tests) bölümündeki denetimleri çalıştırır |
| `-Decoder` | Ayrıca kod çözücü aracını derler |
| `-Emu` | Ayrıca [öykünücü testini](#emu) çalıştırır; `-Emu -Codecs sbc,ldac` yalnızca bu codec'leri test eder |
| `-Release -Arch x64` veya `-Release -Arch arm64` | Yalnızca sürüm betiğini çalıştırır, bkz. [Sürüm paketleri](#release-packages) |

**Betik olmadan** (`build.ps1` betiğinin çalıştırdığı komut):

```bash
cargo build --release -p bluecaster-core-exe -p bluecaster-driver -p bluecaster-ui
```

## Depoyu `--recursive` olmadan kopyaladıysanız

```bash
git submodule update --init --recursive
```

- Bir kitaplığı güncelleştiren her pull işleminden sonra komutu yeniden çalıştırın.
- `extern/` altındaki bir kitaplık `extern/versions.txt` dosyasında belirtilen commit'te değilse derleme durur. Hata iletisi, başka bir sürümle yine de nasıl derleme yapılacağını açıklar.

## Proje yapısı {#project-structure}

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

## Testler {#tests}

```bash
cargo fmt --all --check
cargo test --workspace
cargo clippy --workspace --all-targets -- -D warnings
python tools/check_lang.py
```

`cargo test --workspace` pencereyi de test eder. Ekranların kuralları, çeviriler ve biçimlendirme `ui-model` içindedir ve bu kodun testleri için pencere gerekmez.

### Çekirdek veya bağdaştırıcı olmadan ekranlar

`bluecaster.exe` programını şu ortam değişkenleriyle başlatın:

| Değişken | Etkisi |
|:---------|:-------|
| `BLUECASTER_UI_DEMO` | Çekirdeğin durumunun anlık görüntüsünü içeren bir JSON dosyasının yolu. Dosyanın biçimi `app/src/ui/src/demo.rs` içinde açıklanır |
| `BLUECASTER_UI_ROUTE` | Tek bir ekranı açar |
| `BLUECASTER_UI_SIZE` | Pencere boyutunu ayarlar |

## Sürüm paketleri {#release-packages}

```powershell
pwsh installer/build-release.ps1 -Arch x64
```

Betik, `target/dist` klasörüne şu dosyaları yazar:

- Kurulum programı (`BlueCaster-<version>-win64-setup.exe`)
- Taşınabilir ZIP arşivi
- Sembol ZIP arşivi (kilitlenme dökümleri için `.pdb` dosyaları)
- Güncelleştirici bildirim dosyası

**Gereksinim:** Inno Setup 7.1.0 (`winget install JRSoftware.InnoSetup.7 --version 7.1.0`).

Uygulama içi güncelleştirmelerin imzalanması ve diğer ayrıntılar `installer/README.md` dosyasında açıklanır.

## Donanım olmadan test (tools/emu) {#emu}

`tools/emu`, BlueCaster'dan her codec ile aynı bilgisayardaki sanal bir Bluetooth alıcısına akış yapar. Bağdaştırıcı veya kulaklık gerekmez.

- Yalnızca Windows'da çalışır.
- **Python 3.11 veya üzeri** gerekir.
- Kod çözücü aracı için **CMake** gerekir (Visual Studio ile birlikte gelir).

```bash
python tools/emu/setup_env.py                       # once: creates tools/emu/.venv with pinned packages
cmake -S tools/a2dp_decode -B build/a2dp_decode     # once: the decoder tool
cmake --build build/a2dp_decode --config Release
cargo build --release -p bluecaster-core-exe
python tools/emu/run_test.py                        # every codec and negotiation case
python tools/emu/run_test.py --jobs 8               # same, but 8 cases at a time
```

### Nasıl çalışır

1. `emu_sink.py`, aynı işlem içinde birbirine bağlı iki [Bumble](https://github.com/google/bumble) sanal denetleyicisi çalıştırır.
   - BlueCaster, denetleyicilerden birine TCP (`127.0.0.1`) üzerinden H4 olarak bağlanır.
   - Bumble tabanlı bir A2DP alıcısı diğer denetleyiciyi kullanır ve kendi HCI trafiğini kaydeder.
   - Alıcı SBC (SBC XQ destekli), AAC, aptX, aptX HD, aptX LL, LDAC, LHDC V5, FastStream, Opus, Opus 05, aptX Adaptive ve SSC sunar.
2. `run_test.py`, her codec için `bluecaster-core.exe --cli` programını geliştirme seçenekleriyle çalıştırır:
   - `--hci-tcp`: WinUSB yerine sanal denetleyici
   - `--test-tone`: sistem sesi yerine solda 1 kHz / sağda 1,5 kHz
   - `--duration`
   - `--hci-capture`
   - `BLUECASTER_CONFIG_DIR` ortam değişkeni, BlueCaster'ı ayrı bir ayarlar klasörüne yönlendirir. Böylece sanal alıcıyla eşleştirme, gerçek bağlantı anahtarlarınıza hiçbir zaman dokunmaz.
3. Ardından `bluecaster_decode`, iki HCI yakalamasını da denetler (alıcı tarafını `--received` ile).

### Bir codec ne zaman testi geçer

Aşağıdaki koşulların tümü sağlandığında codec testi geçer:

- istenen codec üzerinde anlaşılmıştır
- `bluecaster_decode`, gönderen veya alan tarafta hiçbir sorun bulmaz
- alıcı, BlueCaster'ın gönderdiği tüm medya paketlerini ve çerçeveleri almıştır ve istenen ses süresinin en az %90'ı gönderilmiştir
- çözülen ses iki tarafta da aynıdır ve test sinyaliyle eşleşir (açık kaynak kod çözücüsü olmayan LDAC, LHDC V5 ve aptX Adaptive hariç)

### Seçenekler

| Seçenek | Açıklama |
|:-------|:------------|
| `--codecs sbc aac ...` | Yalnızca bu codec'leri (`sbc sbcxq aac aptx aptxhd aptxll ldac lhdcv5 faststream opus opus05`) veya anlaşma senaryolarını (örnekleme hızları, düşük bitpool değerleri, SBC çerçeve yapılandırmaları, aptX Adaptive, SSC, ...; `-h` bunları listeler) test eder; varsayılan: tümü |
| `--le-audio [case ...]` | Bunun yerine LE Audio senaryolarını çalıştırır (varsayılan: tümü) |
| `--auracast [case ...]` | Bunun yerine Auracast senaryolarını çalıştırır (varsayılan: tümü) |
| `--scan [case ...]` | Bunun yerine cihaz tarama senaryolarını çalıştırır (`eir`, `name-request`) |
| `--link [case ...]` | Bunun yerine bağlantı senaryolarını çalıştırır (`disconnect`, `device-link`, `device-a2dp`, `device-stream`, `restart-on-link`) |
| `--duration <s>` | Codec başına saniye cinsinden akış süresi (varsayılan 5) |
| `--max-packet <bytes>` | BlueCaster'a aktarılır (en büyük medya paketi boyutu, bkz. [Kullanım](usage)) |
| `--bluecaster <exe>` | Test edilecek çekirdek (varsayılan `target/release/bluecaster-core.exe`) |
| `--decoder <exe>` | Kod çözücü aracı (varsayılan `<build-dir>/a2dp_decode/<config>/bluecaster_decode.exe`) |
| `--build-dir <dir>`, `--config <cfg>` | Kod çözücü aracının derlendiği yer (varsayılan `build`, `Release`) |
| `--base-port <port>` | İlk TCP bağlantı noktası (varsayılan 9101; LE Audio senaryoları +100 kullanır). Birden çok testi aynı anda çalıştırmak için değiştirin |
| `--out <dir>` | Çıktı klasörü (varsayılan `tools/emu/out`) |

### Sonuçlar

- Her codec için `tools/emu/out/<codec>/` klasöründe yakalamalar (`bluecaster.pklg`, `sink.pklg`), günlükler, `bluecaster_decode` raporları ve çözülen WAV dosyaları bulunur.
- Tüm codec'ler testi geçtiğinde çıkış kodu 0 olur.

{: .note }
Sanal bağlantıda radyo yoktur. Test; kodlamayı, paketlemeyi, AVDTP / L2CAP sinyallemesini ve bağımsız bir Bluetooth yığınıyla (Bumble) birlikte çalışabilirliği denetler. Radyo koşullarını, gerçek donanımdaki zamanlamayı veya gerçek kulaklıkların sesi nasıl çaldığını denetlemez.

Bumble paketleri yalnızca test araçlarıdır ve BlueCaster'ın parçası değildir (bkz. THIRD_PARTY_LICENSES.md).

### Linux alıcısı (emu_vhci.py)

`emu_vhci.py`, aynı işi Linux Bluetooth yığını için yapar.

- Linux'ta `emu_vhci.py`, `/dev/vhci` üzerinden BlueZ'ye sanal bir bağdaştırıcı ekler.
- Ardından ölçüm alıcısı `tools/linux_sink`, bu bağdaştırıcıyı gerçek bir bağdaştırıcı gibi kullanır.
- Böylece alıcı donanım olmadan, isteğe bağlı olarak kaybolan veya geciktirilen medya paketleriyle (`--drop`, `--stall`) test edilir.
- Bkz. `tools/linux_sink/README.md`.

## Bağımlılıklar {#dependencies}

- C kitaplıkları git alt modülleridir.
- Rust crate'lerini Cargo indirir. Crate sürümleri `Cargo.lock` içinde sabitlenir ve `cargo deny check` lisanslarını denetler.

| Kitaplık | Yöntem | Sabitlenen sürüm | Lisans |
|:--------|:-------|:---------------|:--------|
| BTstack | git alt modülü | v1.8.3-39-g9edb5d82e | BTstack License (ticari olmayan kullanım koşulu içeren, BSD-3-Clause benzeri) |
| Bluedroid SBC codec'i | kodlayıcı Rust'a taşındı; kod çözücü (testler, araçlar) BTstack'teki kopyadan | BTstack'teki gibi | Apache-2.0 |
| rijndael | BTstack ile birlikte gelir (`3rd-party/rijndael`) | BTstack'teki gibi | Kamu malı (Public domain) |
| liblc3 (lc3-google) | BTstack ile birlikte gelir (`3rd-party/lc3-google`) | BTstack'teki gibi | Apache-2.0 |
| micro-ecc | BTstack ile birlikte gelir (`3rd-party/micro-ecc`) | BTstack'teki gibi | BSD-2-Clause |
| libldac (AOSP) | git alt modülü | android-15.0.0_r36-4-geeee1a3 | Apache-2.0 |
| libopenaptx | git alt modülü | 0.2.0 (güncelleştirmeyin) | LGPL-2.1+ |
| fdk-aac | git alt modülü | v3.0.0 | FDK AAC License |
| LHDC V5 kodlayıcısı | git alt modülü | sabitlendiği gibi | Apache-2.0 |
| libopus | git alt modülü | v1.6.1 | BSD-3-Clause |
| SSC kodlayıcısı | git alt modülü | sabitlendiği gibi | BSD-3-Clause |
| GPUI, Rust crate'leri | Cargo | `Cargo.lock` | MIT / Apache-2.0 ve diğerleri (sürümdeki `licenses/third-party/rust-crates.txt`) |

{: .warning }
BTstack programa bağlandığından, derlediğiniz her BlueCaster kopyası yalnızca kişisel ve ticari olmayan amaçlarla kullanılabilir ve yeniden dağıtılabilir. BlueCaster'ın kaynak kodunun kendisi Apache-2.0 veya MIT çift lisansıyla sunulsa da bu kısıtlama geçerlidir.

Lisansların tüm ayrıntıları için [THIRD_PARTY_LICENSES.md](https://github.com/SeiyaFunaokaJP/BlueCaster/blob/main/THIRD_PARTY_LICENSES.md) dosyasına bakın.
