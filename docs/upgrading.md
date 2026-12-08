---
title: Upgrading from Earlier Versions
layout: default
nav_order: 2.5
---

# Upgrading from Earlier Versions
{: .no_toc }

What changes when you upgrade from an older version, and how earlier versions behaved. New users can skip this page.

## Table of contents
{: .no_toc .text-delta }

1. TOC
{:toc}

---

## Upgrading from v1 {#from-v1}

Run the installer over v1. Profiles, headphone pairings and firmware files carry over, so you don't need to pair the headphones again.

- The installer's **Ready** page lists the earlier versions it will uninstall first (v1, or any 2.0.x).
- If v1 is running, the installer asks you to close it.
- The installer uninstalls v1 but keeps the settings folder.
- An adapter that already has WinUSB (from Zadig) keeps it.
- If **Start with Windows** was on, Windows now starts the new version.
- On first start, v2 copies the v1 settings to `%APPDATA%\BlueCaster\backup\v1\` before reading them.
- If the only adapters on WinUSB were set up with v1, the uninstaller has no record of them. **Restore the original Bluetooth driver** is then off by default.

## Upgrading from 2.0.x (A2DP Windows Bridge) {#from-2x}

BlueCaster 3.0.0 is the new name of A2DP Windows Bridge. Run the installer over the installed 2.0.x. The installer removes the old version automatically and keeps your settings.

- The Start menu entry and the **Start with Windows** entry are renamed to "BlueCaster".
- On first start, 3.0.0 renames the folder `%APPDATA%\A2DPWB` to `%APPDATA%\BlueCaster` and sorts the files into subfolders (see [Settings and Files](architecture#settings-and-files)).
- `backup\v2\` keeps a copy of the 2.0.x settings and pairings. To go back to 2.0.2, copy those files back to `%APPDATA%\A2DPWB`.
- The headphones may keep showing the old Bluetooth name "A2DPWB" until you pair them again.
- 3.0.0 renamed the core's named pipe. Tools that talk to the core must use the new name (see [Integration (IPC)](integration)).

## Settings from Earlier Versions {#usage-earlier}

### Profiles and codec settings {#profiles-merge}

- Settings from before 2.0.2 that chose a codec for any device start with Auto-select off.
- A quality saved by an earlier version that the codec no longer has (aptX Adaptive's Standard / Mobile, AAC's lower levels, ...) loads as High.
- aptX Adaptive set to Low Latency by an earlier version appears on the **aptX Adaptive LL** card.
- Earlier versions let you create several profiles for one device. The first start of a version with the Codecs screen keeps the most recently used profile (otherwise the first) and merges the others into it.
- The merge keeps the other profiles' codec settings (quality, sample rate, bit depth, ABR, SBC setup) for their codecs. Their names, output sources and packet sizes are not kept.
- The original `profiles.json` is saved once as `profiles-before-codecs.json` in the settings folder.
- **Auto's order…** from the 2.0.2 pre-releases (one order for all devices, in developer mode) is no longer used: each device now has its own order.

### Codec fallback {#codec-fallback-earlier}

- Earlier versions had the option **Use another supported codec if this one is not available** instead. The fallback is now always on.
- Some 2.0.2 pre-releases fell back to the next codec below the chosen one, rather than the best one.

### Max media packet size {#max-packet-earlier}

- The packet size used to be a profile setting (under **Advanced**). A device keeps the value of the profile kept for it (see [Profiles and codec settings](#profiles-merge)).
- Profiles saved by v1 before 1.1 take the value that was then set globally.

### LE Audio codec {#le-audio-earlier}

- Earlier versions used LC3 LL as the default, and did not save it when chosen. A device that had LC3 LL now starts with LC3.
- A device set to LC3 keeps it.

### Start with Windows {#autostart-v1}

Installing v2 over v1 turns **Start in the tray** on, because v1 always started in the tray.

### Volume {#volume-earlier}

Earlier versions let a device follow another output device's volume (in developer mode). That choice is no longer used.

### Pairings {#pairings-v1}

v2 reads the link keys that v1 saved, so headphones paired with v1 reconnect without pairing again.

## Hardware notes from earlier versions {#hardware-earlier}

- **Generic RTL8761B dongle (0BDA:A729)**: detected automatically since 2.0.2. In earlier versions, choose RTL8761BU as the chip.
- **Built-in Realtek RTL8852BE (0BDA:4853)**: recognized since 2.0.2-beta.1.
- **ASUS BT400**: reported on v1 (1.0.12–1.0.17) under Windows 10 22H2.
- **"MA530" adapter**: reported on v1.0.9. **UGREEN Bluetooth 5.4 and 6.0 dongles**: reported on 2.0.1.
- **Grado GW100x**: 1.0.9 had no aptX Adaptive encoder and sent classic aptX.
- **LHDC V5**: first confirmed at 1000 kbps / 192 kHz on v1.1.1-beta.1 ([#50](https://github.com/SeiyaFunaokaJP/BlueCaster/issues/50)). v2 uses the same encoder.
- **aptX Adaptive**: first confirmed on an EarFun Air Pro 4+ at 48 kHz on 2.0.2-beta.6 ([#86](https://github.com/SeiyaFunaokaJP/BlueCaster/issues/86)).
- **OPPO Enco Free4**: the one-time Hi-Res request in 2.0.2-beta.18 is not yet confirmed on these earbuds.
- **Huawei FreeBuds Pro 4**: offered only SBC and AAC on 1.0.16. Later versions switch them to "sound quality first" mode when LDAC is chosen.
- **Huawei FreeBuds Neo**: offered only SBC and AAC on 2.0.1. LDAC has worked since 2.0.2-beta.13.
- **EDIFIER W820NB**: LDAC failed on 1.0.16. A fix shipped in 1.0.17 but is not confirmed yet.
- **EncoDeck**: the RFCOMM passthrough for earbud settings needs BlueCaster 2.0.2-beta.10 or later.

## Wireless reports so far {#wireless-reports}

### App bugs that sounded like radio problems {#wireless-app-bugs}

All are fixed in the current release:

- 2.0.1 sent audio faster than real time when a virtual cable delivered it late. This caused alternating seconds of sound and silence.
- After Disconnect > Connect, the stream stuttered until the app was restarted.
- A stale Bluetooth stack refused to connect after sleep, a long session or many restarts.
- Before 2.0.2, Disconnect kept the link, so the headphones could not connect to a phone.

### What the reports turned out to be {#reports}

Every wireless-related report so far, grouped by its eventual cause.

| Cause | Reports | Examples |
|:--|:--|:--|
| **Environment**: the radio, the placement, another device | About a third | 2.4 GHz Wi-Fi on the same channels, a gaming-mouse receiver next to the adapter, a second active Bluetooth adapter, dual connection and a running companion app, a bit rate without headroom on true-wireless earbuds, a weak signal from small earbuds, a firmware file that was a saved web page |
| **Headphones**: what they offer a PC | About a quarter | LDAC only after Huawei's sound-quality mode, LHDC V5 limited to 400 kbps by the headphones' own mode, Hi-Res set over OPPO's protocol, a codec held for the phone |
| **App**: a bug in BlueCaster, all fixed | Under half | Audio sent faster than real time with a virtual cable, stutter after Disconnect > Connect, a stale Bluetooth stack after sleep or many restarts, the link kept after Disconnect, headphones that connect first mistaken for a wrong key, a codec cache that hid LDAC, adapters not recognized (a chip, a USB class, a driver binding that was not live yet) |

What stands out:

- **Stutter and dropouts split about evenly** between the app (timing bugs in 2.0.1 and the first 2.0.2 betas) and the environment. The two measured interference cases look the same: the sent bitrate falls to 550 to 800 kbps, the send queue fills, and the adapter's channel map goes to 79 of 79.
- **Connecting problems were mostly the app**, nearly all on one path: the headphones opening the connection themselves after being turned on. The Bluetooth emulator cannot reproduce that path, so these fixes rely on users' logs.
- **"Codec missing" and "bit rate stuck" were the headphones** deciding what to offer a PC, usually steered by their companion app.
- Some problems **looked like radio but were not**: silence with AAC on one model (the frame format), Windows output left on the virtual cable after the headphones went off, a few seconds of sound on the speakers while a codec change reconnects, and sound on wired headphones too (how System Loopback works).

### Findings behind the checklist {#wireless-findings}

- **Second adapter and dual connection**: a long-time tester named these two as the causes of unstable connections and codec switching. Codec switching became much smoother once the companion app was disconnected.
- One pair of headphones refused a first connection while still connected to a phone with LE Audio on.
- A gaming-mouse receiver next to the adapter, on a PC with no Wi-Fi adapter to steer AFH, limited the link to about 750 kbps. The adapter marked up to 46 of the 79 channels as bad. On that link, anything above 500 kbps cut out while ABR had zero drops.
- Earbuds a metre from the adapter still had a weak signal, enough for a dropout every few minutes near the bit rate limit.
- SBC XQ above bitpool 36 went silent on budget earbuds whose SBC capability allowed 53. On the same earbuds, LHDC V5 dropped at random where LDAC was steady.
- A clean link can carry a high bit rate: a laptop's built-in adapter streamed LDAC 990 kbps for 5 minutes with 0 packets lost.
