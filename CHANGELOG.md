# Changelog

All notable changes in this fork (**Zyrium/A2DP-Windows-Bridge**) are documented in this file.

## [v3.1.9] - 2026-12-20

### Upstream Sync
- Merged upstream **BlueCaster v3.1.9** (`SeiyaFunaokaJP/BlueCaster`) cleanly with zero merge conflicts, including Auracast receiver & stream improvements, media EQ updates, Windows speech support, and vendor/BLE refinements.
- Updated `app/lang/pt-BR.json` (`2201` keys, `0` missing keys vs `en.json`).

## [v3.1.8] - 2026-12-15

### Upstream Sync
- Merged upstream **BlueCaster v3.1.8** (`SeiyaFunaokaJP/BlueCaster`), including custom Realtek firmware loading fixes, GAIA EQ/ANC calibration, vendor GATT probing, LHDC V5 bitrate improvements, Shift+digit shortcut recording, HFP stray RFCOMM fixes, and wrapped-tab UI flicker fixes.
- Resolved merge conflicts in `bt-host` (`le/core.rs`), `ipc` (`access.rs`, `bindings/Event.ts`), and `bluecaster-ui` (`screens/mod.rs`) preserving all `Qcy*` and `Fones` integrations.
- Updated `app/lang/pt-BR.json` (`2186` keys, `0` missing keys vs `en.json`).

## [v3.1.6] - 2026-12-14

### Upstream Sync
- Merged upstream **BlueCaster v3.1.6** (`SeiyaFunaokaJP/BlueCaster`), including A2DP Sink (`a2dp-sink`), PC Link, More Headphones / earbuds EQ (`buds_eq`), shortcut keys, MediaTek/Intel/Broadcom/Realtek driver & firmware improvements, and GPUI UI updates.
- Resolved `bt-host` (`gatt_client::waiting_for`) for `Op::WriteNoResponse`, `ipc/bindings/Event.ts` (`Event::Qcy`), `home.rs` (`bitrate_picker`), and kept the fork's `.github/workflows/release.yml`.
- Updated `app/lang/pt-BR.json` (`2111` keys, `0` missing keys vs `en.json`).

## [v3.1.3] - 2026-12-08

### Upstream Sync
- Merged upstream **BlueCaster v3.1.3** (`SeiyaFunaokaJP/BlueCaster`), including the new pure-Rust **GPUI** desktop UI (`gpui-kit`, replacing Tauri + SolidJS/TypeScript), official `pt-BR` & `tr` translations, and core/BLE improvements.
- Updated `.github/workflows/release.yml` to remove obsolete Node.js / pnpm setup steps.

### Ported Fork Features (GPUI / Rust)
- **QCY MeloBuds N70 (`Fones` screen in `app/src/ui/src/screens/fones.rs`)**:
  - Rewrote the `Fones` screen in native Rust/GPUI with three tabs (`Principal`, `Equalizador e gestos`, `Ajustes`), wired into `RouteName::Fones`, `shell.rs`, and `ui-model::store::Store.qcy`.
  - Preserved auto-refresh on connect, plain BLE GATT (`le_connect_plain`, `LeCore` with `le_keys`), and all QCY controls (noise control/scenes, game/sleep/wind modes, 10-band EQ + 8 presets, touch gestures, wear detection, LDAC & multipoint toggles, auto-off, read-only prompt volume).
  - Kept the clean UI without "Teste de escrita" banner or "Verificado" / "Em teste" badges.
- **Home screen bitrate picker**:
  - Ported `bitrate_picker` to GPUI on the **Home** device card (`app/src/ui/src/screens/home.rs` + `choose_quality` in `codecs.rs`).
  - Preserved `sq` and `mq` quality levels in `ui-model::codecs` for **SBC XQ** (`~552`/`~512`/`~385 kbps`), **SBC** (`~345`/`~229`/`~133 kbps`), and **AAC** (`256`/`192`/`128 kbps`).
- **Localization**:
  - Merged upstream `app/lang/pt-BR.json` with all `fones.*` strings (`1846` keys, `0` missing keys vs `en.json`).

## [v3.0.4] - 2026-11-26

### Upstream Sync
- Merged upstream **BlueCaster v3.0.4** (`SeiyaFunaokaJP/BlueCaster`), including adapter selection, CSR8510 SCO fixes, reliable settings saving, experimental LE Audio & Auracast updates, and HID prototype support.
- Added `QcyState`, `QcyRefresh`, `QcyReconnect`, and `QcySet` to IPC service access rules (`app/src/crates/ipc/src/access.rs`).

### QCY MeloBuds N70 (`Fones` / `Earbuds`)
- **Automatic BLE GATT without LE Audio / Developer mode**: enabled `LeCore` for plain BLE GATT (`le_connect_plain`, `le_scan_until`, `le_core_ready`) so QCY control works alongside Classic A2DP (`LDAC` / `SBC XQ`) without enabling LE Audio streaming or Developer mode.
- **Auto-refresh on connect**: automatically refreshes QCY state in the background when a QCY headset connects (`state.rs` + `qcy_live::should_auto_refresh`).
- **Complete QCY control mapping**: unlocked and wired end-to-end (`qcy-protocol` → `qcy_live` → `ipc` → `src-tauri` → `Fones.tsx`):
  - LDAC toggle (`0x23`)
  - Multipoint toggle (`0x24`)
  - Auto power-off (`0x14`: Never, 5, 15, 30, 60 min)
  - 10-band Equalizer (`0x22`: 8 built-in presets + custom curve)
  - Touch Gestures (`0x2B`: double tap & long press for left/right earbuds)
  - Prompt volume (`0x1D`) kept read-only (ignored by N70 firmware).
- **UI cleanup**: removed the "Teste de escrita" banner and "Verificado" / "Em teste" badges from `Fones.tsx`.

### Audio & Bitrate Controls
- **Home screen bitrate picker**: added `BitratePicker` on the **Home** (`Início`) device card (`Home.tsx` + `chooseQuality` in `Codecs.tsx`) to switch bitrate/quality directly when the active codec supports multiple levels.
- **Additional codec quality levels**: exposed `sq` (Medium) and `mq` (Low) levels in `codecs.ts` for:
  - **SBC XQ**: `~552 kbps` / `~512 kbps` / `~385 kbps`
  - **SBC**: `~345 kbps` / `~229 kbps` / `~133 kbps`
  - **AAC**: `256 kbps` / `192 kbps` / `128 kbps`

### Localization & Docs
- Updated Brazilian Portuguese (`app/lang/pt-BR.json`) with all 149 new strings from v3.0.3 / v3.0.4 (1421 keys total).
- Updated `README.md` and added `CHANGELOG.md`.

## [v3.0.2] - 2026-11-20

- Merged upstream **BlueCaster v3.0.2**.
- Added `qcy-protocol` crate and `Fones` screen with initial QCY MeloBuds N70 support (battery, noise control, game mode, sleep mode, wind reduction, wear detection).
- Added full Brazilian Portuguese (`pt-BR`) translation.
- Added GitHub Actions Windows x64 release workflow (`.github/workflows/release.yml`).
