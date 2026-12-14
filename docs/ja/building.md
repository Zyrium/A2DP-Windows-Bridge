---
title: ビルド
layout: default
parent: ホーム
nav_order: 3
---

# ソースからビルド
{: .no_toc }

## 目次
{: .no_toc .text-delta }

1. TOC
{:toc}

---

## 必要なもの {#requirements}

- **Rust**。[rustup](https://rustup.rs/) で入れます。このプロジェクトで使うバージョン（`rust-toolchain.toml` で指定）は、初回ビルド時に自動でインストールされます
- **Visual Studio 2022 以降**（Build Tools でも可）と「C++ によるデスクトップ開発」ワークロード。C のライブラリ（BTstack、コーデック）を MSVC でコンパイルするために必要です
- **Git**（サブモジュールの取得）
- `build.ps1` / `build.bat` 用に **PowerShell 7**（`pwsh`。`winget install Microsoft.PowerShell`）
- チェック（`tools/check_lang.py`）と[エミュレーターテスト](#emu)用に **Python 3.11 以降**
- **ARM64 版をビルドするとき**:
  - Visual Studio のコンポーネント「MSVC v143 - VS 2022 C++ ARM64 ビルド ツール」
  - x64 の PC では、さらに「Windows 用 C++ Clang コンパイラ」。rustls の `ring` が ARM64 のコードを clang でアセンブルするためです。`installer/build-release.ps1` は Visual Studio の clang を自動で見つけます。

## クイックビルド {#quick-build}

```bash
git clone --recursive https://github.com/SeiyaFunaokaJP/BlueCaster.git
cd BlueCaster
pwsh ./build.ps1
```

エクスプローラーで `build.bat` をダブルクリックしても同じです。`build.bat` は `build.ps1` を実行し、最後にキー入力を待ちます。`build.bat -Test` のようにスイッチも渡せます。

`build.ps1` は、まず Rust とサブモジュールがそろっているかを確認します。続いて、3 つのプログラムを `target/release/` に作成します。

| プログラム | 役割 |
|:--------|:-----|
| `bluecaster-core.exe` | 常駐するコア: Bluetooth、音声、トレイ。`bluecaster-core.exe --cli` を使うと、ウィンドウなしで配信できます |
| `bluecaster.exe` | ウィンドウ |
| `bluecaster-driver.exe` | WinUSB ドライバーの割り当てと復元を行う、管理者権限のヘルパー |

{: .note }
3 つのプログラムは同じフォルダーに置いてください。

### スイッチ {#switches}

| スイッチ | 動作 |
|:-------|:-------|
| `-Debug` | 開発プロファイル、`target/debug/` |
| `-Test` | [テスト](#tests)のチェックも実行 |
| `-Decoder` | デコーダーツールもビルド |
| `-Emu` | [エミュレーターテスト](#emu)も実行。`-Emu -Codecs sbc,ldac` で指定したコーデックだけをテスト |
| `-Release -Arch x64` または `-Release -Arch arm64` | リリーススクリプトだけを実行。[リリースパッケージ](#release-packages)を参照 |

**スクリプトを使わない場合**（`build.ps1` が実行するコマンド）:

```bash
cargo build --release -p bluecaster-core-exe -p bluecaster-driver -p bluecaster-ui
```

## `--recursive` なしでクローン済みの場合 {#if-you-already-cloned-without---recursive}

```bash
git submodule update --init --recursive
```

- ライブラリを更新する pull のあとも、このコマンドを実行してください。
- `extern/` のライブラリが `extern/versions.txt` に記載されたコミットと異なると、ビルドは停止します。それでも別のバージョンでビルドする方法は、エラーメッセージに表示されます。

## プロジェクト構成 {#project-structure}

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

## テスト {#tests}

```bash
cargo fmt --all --check
cargo test --workspace
cargo clippy --workspace --all-targets -- -D warnings
python tools/check_lang.py
```

`cargo test --workspace` はウィンドウもテストします。各画面のルール、翻訳、表示の書式は `ui-model` にあり、ウィンドウを開かずにテストできます。

### コアやアダプターなしで画面を確認する {#screens-without-a-core-or-an-adapter}

次の環境変数を設定して、`bluecaster.exe` を起動します。

| 環境変数 | 動作 |
|:---------|:-------|
| `BLUECASTER_UI_DEMO` | コアの状態のスナップショットを入れた JSON ファイルのパス。ファイルの形式は `app/src/ui/src/demo.rs` に説明があります |
| `BLUECASTER_UI_ROUTE` | 特定の画面を開く |
| `BLUECASTER_UI_SIZE` | ウィンドウのサイズを指定する |

## リリースパッケージ {#release-packages}

```powershell
pwsh installer/build-release.ps1 -Arch x64
```

スクリプトは、次のファイルを `target/dist` に出力します。

- インストーラー（`BlueCaster-<version>-win64-setup.exe`）
- ポータブル版の zip
- シンボルの zip（クラッシュダンプ用の `.pdb` ファイル）
- 更新用のマニフェスト

**必要なもの**: Inno Setup 7.1.0（`winget install JRSoftware.InnoSetup.7 --version 7.1.0`）。

アプリ内更新の署名などの詳細は、`installer/README.md` を参照してください。

## 実機なしでのテスト（tools/emu） {#emu}

`tools/emu` は、BlueCaster からすべてのコーデックを同じ PC 上の仮想 Bluetooth シンクに配信します。アダプターもヘッドホンも不要です。

- Windows 専用です。
- **Python 3.11 以降**が必要です。
- デコーダーツール用に **CMake**（Visual Studio に同梱）が必要です。

```bash
python tools/emu/setup_env.py                       # once: creates tools/emu/.venv with pinned packages
cmake -S tools/a2dp_decode -B build/a2dp_decode     # once: the decoder tool
cmake --build build/a2dp_decode --config Release
cargo build --release -p bluecaster-core-exe
python tools/emu/run_test.py                        # every codec and negotiation case
python tools/emu/run_test.py --jobs 8               # same, but 8 cases at a time
```

### 仕組み {#how-it-works}

1. `emu_sink.py` は、プロセス内のリンクでつないだ 2 つの [Bumble](https://github.com/google/bumble) 仮想コントローラーを動かします。
   - BlueCaster は、そのうち 1 つに H4 over TCP（`127.0.0.1`）で接続します。
   - もう 1 つは Bumble の A2DP シンクが使い、HCI の通信を記録します。
   - このシンクは SBC（SBC XQ 対応）、AAC、aptX、aptX HD、aptX LL、LDAC、LHDC V5、FastStream、Opus、Opus 05、aptX Adaptive、SSC を提示します。
2. `run_test.py` は、コーデックごとに `bluecaster-core.exe --cli` を開発用のオプション付きで実行します。
   - `--hci-tcp`: WinUSB の代わりに仮想コントローラーを使う
   - `--test-tone`: システムの音の代わりに左 1 kHz / 右 1.5 kHz のトーン
   - `--duration`
   - `--hci-capture`
   - 環境変数 `BLUECASTER_CONFIG_DIR` で別の設定フォルダーを指定します。そのため、仮想シンクとのペアリングが実際のリンクキーに影響することはありません。
3. 最後に、両方の HCI キャプチャを `bluecaster_decode` で検査します（シンク側には `--received` を付けます）。

### 合格の条件 {#when-a-codec-passes}

次の条件をすべて満たすと、そのコーデックは合格です。

- 指定したコーデックでネゴシエーションされた
- 送信側と受信側のどちらでも `bluecaster_decode` が問題を見つけない
- BlueCaster が送ったメディアパケットとフレームをシンクがすべて受信し、指定した長さの 90% 以上の音声が送信された
- デコードした音声が両側で一致し、テストトーンと合っている（オープンソースのデコーダーがない LDAC、LHDC V5、aptX Adaptive を除く）

### オプション {#options}

| オプション | 説明 |
|:-------|:------------|
| `--codecs sbc aac ...` | これらのコーデック（`sbc sbcxq aac aptx aptxhd aptxll ldac lhdcv5 faststream opus opus05`）またはネゴシエーションのケース（サンプルレート、低い bitpool、SBC のフレーム設定、aptX Adaptive、SSC、...。`-h` で一覧を表示）だけをテスト。既定: すべて |
| `--le-audio [case ...]` | 代わりに LE Audio のケースを実行（既定: すべて） |
| `--auracast [case ...]` | 代わりに Auracast のケースを実行（既定: すべて） |
| `--scan [case ...]` | 代わりにデバイス検索のケースを実行（`eir`、`name-request`） |
| `--link [case ...]` | 代わりにリンクのケースを実行（`disconnect`、`device-link`、`device-a2dp`、`device-stream`、`restart-on-link`） |
| `--duration <s>` | コーデックごとの配信時間（秒。既定 5） |
| `--max-packet <bytes>` | BlueCaster に渡す値（最大メディアパケットサイズ。[使い方](usage)を参照） |
| `--bluecaster <exe>` | テストするコア（既定 `target/release/bluecaster-core.exe`） |
| `--decoder <exe>` | デコーダーツール（既定 `<build-dir>/a2dp_decode/<config>/bluecaster_decode.exe`） |
| `--build-dir <dir>`、`--config <cfg>` | デコーダーツールをビルドした場所（既定 `build`、`Release`） |
| `--base-port <port>` | 最初の TCP ポート（既定 9101。LE Audio のケースは +100）。複数のテストを同時に実行するときに変更する |
| `--out <dir>` | 出力先のフォルダー（既定 `tools/emu/out`） |

### 結果 {#results}

- コーデックごとに、`tools/emu/out/<codec>/` にキャプチャ（`bluecaster.pklg`、`sink.pklg`）、ログ、`bluecaster_decode` のレポート、デコードした WAV ファイルが保存されます。
- すべてのコーデックが合格すると、終了コードは 0 になります。

{: .note }
仮想リンクには無線部分がありません。エンコード、パケット化、AVDTP / L2CAP のシグナリング、独立した Bluetooth スタック（Bumble）との相互接続は確認できます。電波の状態、実機でのタイミング、実際のヘッドホンでの再生は確認できません。

Bumble のパッケージはテスト用のツールで、BlueCaster には含まれません（THIRD_PARTY_LICENSES.md を参照）。

### Linux の受信機（emu_vhci.py） {#linux-receiver-emu_vhcipy}

`emu_vhci.py` は、同じことを Linux の Bluetooth スタックに対して行います。

- Linux 上で、`emu_vhci.py` が `/dev/vhci` を通じて BlueZ に仮想アダプターを接続します。
- 測定用受信機 `tools/linux_sink` は、そのアダプターを実際のアダプターと同じように使います。
- これにより、受信機を実機なしでテストできます。メディアパケットの欠落や遅延も再現できます（`--drop`、`--stall`）。
- 詳しくは `tools/linux_sink/README.md` を参照してください。

## 依存関係 {#dependencies}

- C のライブラリは git サブモジュールです。
- Rust のクレートは Cargo が取得します。バージョンは `Cargo.lock` で固定し、ライセンスは `cargo deny check` で確認します。

| ライブラリ | 取得方法 | 固定バージョン | ライセンス |
|:--------|:-------|:---------------|:--------|
| BTstack | git サブモジュール | v1.8.3-39-g9edb5d82e | BTstack License（非商用条項付きの BSD-3-Clause 類似ライセンス） |
| Bluedroid SBC コーデック | エンコーダーは Rust に移植。デコーダー（テスト、ツール）は BTstack 同梱のもの | BTstack に準拠 | Apache-2.0 |
| rijndael | BTstack に同梱（`3rd-party/rijndael`） | BTstack に準拠 | パブリックドメイン |
| liblc3 (lc3-google) | BTstack に同梱（`3rd-party/lc3-google`） | BTstack に準拠 | Apache-2.0 |
| micro-ecc | BTstack に同梱（`3rd-party/micro-ecc`） | BTstack に準拠 | BSD-2-Clause |
| libldac (AOSP) | git サブモジュール | android-15.0.0_r36-4-geeee1a3 | Apache-2.0 |
| libopenaptx | git サブモジュール | 0.2.0（更新しないこと） | LGPL-2.1+ |
| fdk-aac | git サブモジュール | v3.0.0 | FDK AAC License |
| LHDC V5 エンコーダー | git サブモジュール | 固定したコミット | Apache-2.0 |
| libopus | git サブモジュール | v1.6.1 | BSD-3-Clause |
| SSC エンコーダー | git サブモジュール | 固定したコミット | BSD-3-Clause |
| GPUI、Rust のクレート | Cargo | `Cargo.lock` | MIT / Apache-2.0 など（リリースの `licenses/third-party/rust-crates.txt`） |

{: .warning }
BTstack をリンクしているため、自分でビルドした BlueCaster も、個人的かつ非商用の目的でのみ使用・再配布できます。BlueCaster のソースコード自体が Apache-2.0 / MIT のデュアルライセンスであっても同じです。

ライセンスの詳細は [THIRD_PARTY_LICENSES.md](https://github.com/SeiyaFunaokaJP/BlueCaster/blob/main/THIRD_PARTY_LICENSES.md) を参照してください。
