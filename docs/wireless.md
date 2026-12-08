---
title: Dropouts and Connection Problems
layout: default
nav_order: 3.4
---

# Dropouts and Connection Problems
{: .no_toc }

Sound that cuts out or stops, a connection that fails, or a lower bit rate than expected? Check the common causes below before you [report](#reporting).

## Table of contents
{: .no_toc .text-delta }

1. TOC
{:toc}

## Check these first {#checklist}

Most "poor connection" reports so far came down to one of these causes. Bluetooth shares the 2.4 GHz band with Wi-Fi and other wireless devices, and earbuds have tiny antennas.

{: .note }
Try one check at a time and listen for a few minutes in between. If the dropouts stop, you have found the cause. The bug report form has a checkbox for each check.

### 1. Turn off the other Bluetooth adapters in this PC

The PC's built-in Bluetooth keeps transmitting next to BlueCaster's adapter. The headphones' app on the PC may also connect through the built-in adapter, giving the headphones a second link.

**What to do**: disable the built-in adapter in Device Manager, at least for the test. Home shows a notice when BlueCaster detects another active adapter.

### 2. Give the headphones one connection only

Every connection uses air time. While multipoint (dual connection) is on, some headphones also offer fewer codecs or a lower bit rate. Sony headphones turn LDAC off. The headphones' companion app counts too, even if you only use it for battery or EQ.

**What to do**, for the test:

1. Turn dual connection off in the headphones' app.
2. Turn Bluetooth off on the phone.
3. Close the companion app on the phone and the PC.
4. Connect from BlueCaster again.

### 3. Move the adapter

- Use a **USB 2.0 port** or a short USB extension cable. USB 3 ports radiate noise in the 2.4 GHz band.
- Keep the adapter **away from other wireless receivers**, such as mouse, keyboard and headset dongles.
- Keep the adapter **in line of sight of the headphones**. An extension cable that brings the adapter onto the desk helps most.

### 4. Keep 2.4 GHz Wi-Fi away from the link

Put this PC on 5 or 6 GHz Wi-Fi. If you can, move the phone and nearby devices too.

With AFH on Auto, BlueCaster tells the adapter to avoid this PC's 2.4 GHz Wi-Fi channel. If the PC is wired, has no Wi-Fi or isn't on the router's 2.4 GHz network:

1. Find the router's channel on its admin page, or with a Wi-Fi analyzer app.
2. If the channel changes on its own, set a fixed channel on the router.
3. Enter the channel under **Adapters > Radio > Avoid Wi-Fi channels > Manual**, for example `6` or `11`.

In one report, this cut LDAC 990 kbps losses from about 1,700 packets in 5 minutes to 33 in 15 minutes. See [Link Quality and AFH](usage#link-quality).

### 5. Give the link headroom

A Bluetooth link carries a little over 1 Mbps at best. LDAC 990 kbps, LHDC V5 900 or 1000 kbps and SBC XQ at a high bitpool leave almost nothing for retransmissions. True-wireless earbuds also relay the audio between the buds.

**What to do**:

- Try **ABR**, or one step lower: LDAC 660, LHDC V5 500, SBC XQ bitpool 29 to 36.
- If the dropouts stay with **SBC or AAC**, the bit rate is not the cause.
- Pair the headphones with a phone and try the same codec and bit rate in the same spot. If they drop out there too, the limit is on the headphones' side.

### 6. Update BlueCaster

Several stutters that sounded like radio problems were app bugs, fixed in the current release ([Updates](usage#updates)).

## Reading Link Quality {#link-quality}

**Diagnostics > Link Quality** (and the graph on Home) shows whether the problem lies in the radio, the PC or the app. Attach a screenshot taken while the problem happens to your report.

| What you see | What it means | Points to |
|:--|:--|:--|
| **Signal vs. ideal** at about -25 dB or less | 0 is the adapter's ideal level. At -30, sound can still play but has no margin | Radio: distance, your body, adapter placement |
| **Send queue** full, **packets dropped before sending** growing, bitrate below the codec's | The link cannot carry this bit rate right now | Interference, or too high a bit rate |
| **Channel hopping (AFH)** jumping, or stuck at 79 while packets are lost | The adapter marks channels as bad | Interference: Wi-Fi, other receivers, a second Bluetooth adapter |
| **Audio dropped at capture** growing, Home says **PC busy** | The PC did not deliver the audio in time | The PC: load, the capture device, a virtual cable |
| Everything looks normal, but the sound is silent or stutters | The link and the PC are fine | The app or the headphones: report it with the diagnostic bundle |

The PC cannot see what arrives at the headphones. The [peer receiver test](advanced#receiver) measures that with a Linux PC.

## What the headphones decide {#headphones}

The headphones tell BlueCaster which codecs and bit rates they accept, and BlueCaster follows that, as Android does. So "only 400 kbps" or "LDAC is missing" is often not a link problem. To see what they offer, read [Checking What Your Headphones Offer](usage#codec-fallback).

- **Huawei FreeBuds** offer LDAC only in "prioritize sound quality" mode with multi-connect off. BlueCaster requests that mode when you choose LDAC with Auto-select off.
- **LHDC V5 headphones** set a maximum bit rate, often through their app's mode (for example 400 kbps in 96 kHz mode, 1000 kbps in 192 kHz mode).
- **OPPO earbuds**: BlueCaster requests Hi-Res when LHDC V5 streams with ABR off, and reconnects once. Not confirmed on real earbuds yet.
- **ABR** keeps LHDC V5 at 400 kbps or below, as on Android.
- A codec that the headphones **hold for another device** is missing while that device is connected ([details](usage#sep-in-use)).

## Connecting fails {#connecting}

The error on Home says what happened. [Connection Timeouts](usage#connection-timeouts) explains each message. Radio-related messages:

| Message | Cause | What to do |
|:--|:--|:--|
| **The device did not respond** (Page Timeout) | The device is off, out of range or not in pairing mode. Or the adapter has no firmware loaded | Turn the device on, bring it closer, or put it in pairing mode. **Adapters** shows the firmware status |
| **The connection dropped right away** | Radio conditions, or the headphones are busy with another device | Try again, or move the adapter |
| **Authentication failed**, or `signaling connection failed (0x66)` in the log | The headphones kept a key from an earlier pairing, usually with Windows Bluetooth | See the steps below |
| `(0x67)` in the log | The headphones are busy with another device, such as a phone with LE Audio on | See the steps below |

For a key or busy error:

1. Disconnect the other devices.
2. Turn LE Audio off in the headphones' app.
3. Put the headphones into pairing mode and connect once.

Also check:

- **Realtek adapter without firmware**: the scan finds nothing and every connection times out. Make sure the firmware file is a real `.bin`, not a saved web page.
- **Headphones won't connect to the phone**: **Disconnect** releases them. If you switch devices by turning the headphones off and on, turn off **Reconnect automatically**.

## Reporting {#reporting}

If the checks did not find the cause, open a [bug report](https://github.com/SeiyaFunaokaJP/BlueCaster/issues/new?template=bug_report.yml) and tick what you tried. To help us find the cause:

1. In **Diagnostics > Report a problem**, set **Verbose logging** to **Detailed (debug)** and reproduce the problem.
2. The **diagnostic bundle**: **Diagnostic bundle > Save…** with **Include HCI captures** on, then **Report on GitHub**.
3. A **screenshot of Link Quality** while the problem happens.
4. Whether it also happens with **SBC or AAC**, and at a **lower bit rate**.
5. Your answers to the form's questions on dual connection, other Bluetooth adapters and Wi-Fi.
