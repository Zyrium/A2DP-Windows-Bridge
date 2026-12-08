---
title: AFH Blend (developer note)
layout: default
nav_exclude: true
english_only: true
---

# AFH Blend - developer note

**Blend** is an AFH policy alongside Auto, Off and Manual. Blend avoids the
channels that Wi-Fi scans and the controller's own AFH map point at.

- Available only in developer mode: `blend-mild`, `blend-medium`, `blend-strong`.
- Without developer mode the core runs a saved `blend-*` as `auto`.
- What users see is described in [Blend](advanced#afh-blend).

{: .warning }
Blend is not the default. Blend must not become the default until the measurements below show that it helps.

## Why

Auto avoids only the 2.4 GHz Wi-Fi channel the PC is connected to.

Avoiding every loud access point went wrong. On 2026-10-17, v1 and early v2
avoided every access point at -75 dBm or louder:

- That removed a loud but idle neighbour's channel 11 and left 56 of 79 channels.
- Gaps over 40 ms rose from about 6 to 30-95 a minute.

A loud access point alone is not evidence of interference. The controller's own
AFH map is evidence: the map shows which channels the radio found bad.

Blend combines both signals and keeps far more channels than the
specification's minimum of 20.

## How it decides

| Part | Where |
|:--|:--|
| Code | `app/src/crates/bt-host/src/afh.rs` (`blend`, `ControllerHistory`) |
| Tests | `app/src/crates/bt-host/tests/afh.rs` |
| Scans | `app/src/crates/core/src/adapter.rs` (`WifiAfh`) |

### Scores

Per Bluetooth channel n (2402 + n MHz):

| Signal | Value 0..1 |
|:--|:--|
| Wi-Fi | access points heard within +-11 MHz, power summed; -90 dBm = 0, -50 dBm = 1, linear in dB between |
| Controller | share of the last 24 Read AFH Channel Map readings (one every 5 s, about 2 minutes) that left n out |

- **Score** = mean of the signals present. A single signal counts in full.
  With no signal, the score is 0.
- **Not counted**:
  - readings of channels the host classification marked bad (the controller leaves those
    out because it was told to)
  - the 2 readings after a new classification
- **Expiry**: observations older than 120 readings (10 minutes) expire. A
  channel kept out long enough loses its controller signal and is judged by
  Wi-Fi alone.

### Choosing the channels to avoid

1. The PC's own 2.4 GHz channel is avoided first, exactly as in Auto.
2. Next come channels at or above the threshold, highest score first, until
   the floor is reached.
3. A channel that Blend marked bad last time needs 0.1 less (hysteresis).

| Strictness | Threshold | Channels kept at least |
|:--|:--|:--|
| Mild | 0.75 | 56 (one Wi-Fi channel's worth) |
| Medium (chosen first) | 0.55 | 48 |
| Strong | 0.35 | 40 |

### What this means for results

- With the PC on 2.4 GHz Wi-Fi, Mild behaves exactly like Auto (Auto already leaves 56).
- A loud (-55 dBm) access point that the controller keeps using scores 0.44,
  so only Strong avoids it. At -75 dBm (the 2026-10-17 trap) no strictness does.
- Without location access there is no scan, and the controller's map
  decides alone. Blend then only reinforces what the controller already
  does. That may still matter, because the controller re-tests left-out channels.
- The classification is recomputed every 30 s, as in Auto.

### Wi-Fi scan

- The scan is `win_sys::wlan::scan_24ghz` (WlanScan, then the BSS list).
- The scan runs on a separate thread every 120 s while Blend is active.
- Scanning stops 3 minutes after the last classification that needed a scan.
- A scan older than 10 minutes is ignored.

{: .note }
A scan briefly takes the PC's Wi-Fi off its channel, which may itself cause
gaps. That is why the plan below has a scan-only control.

### Debug log

- One line per classification:
  `AFH blend medium: 52 of 79 usable, left out 24-46, 60-63; scan 7 access points, controller readings 84`
- One line per scan: `AFH blend: scan heard ch 6 -48 dBm, ...`

## Measurement plan

Goal: for each strictness, compare gaps over 40 ms per minute and dropouts
per minute against Auto. Use real adapters, in environments where Auto is
known to work well and where it does not.

### Setup

- **Sender**: the Windows PC with a build of this branch and the adapter under test.
  - Start with the UB500 / RTL8761BU from the 2026-10-17 test, then every other
    adapter at hand: Intel, Broadcom, CSR.
  - Use a copy of the settings folder via `BLUECASTER_CONFIG_DIR`, never the real one.
- **Receiver**: `tools/linux_sink` on a Linux PC, as in
  [Peer Receiver Test](advanced#receiver).
  - BlueCaster is the central, so the host classification applies just as it
    does with headphones.
  - Keep sender and receiver at fixed positions, 3 m apart, the same for every run.
  - Note which receiver adapter was used.
- **Codec**: LDAC 990 kbps (the most demanding) for all runs. Then one round
  with SBC to confirm that nothing behaves fundamentally differently.
- **Location access** on for the CLI (`Diagnostics > Radio > Scan` lists
  networks). One extra round with location access off checks the controller-only path.

### Metrics

From the receiver's CSV (`--csv`, one row per second, counters cumulative
for the stream):

- **Gaps over 40 ms per minute**: `long_gaps`, last row minus the row at
  minute 2, divided by the minutes between them
- **Dropouts per minute**: `underruns`, calculated the same way (200 ms playout buffer)

Also record for each run:

- `lost` / `late`
- the sender's packets dropped before sending (CLI end summary)
- the channels in use (sender log `radio: AFH mode ... channels in use`)
- the blend lines above

To cross-check against the 2026-10-17 method, do one run per policy with
`--hci-capture` (gaps between Number Of Completed Packets events).

### Runs

- Each run lasts 10 minutes.
- Report the first 2 minutes separately: Blend has no controller history yet.
- Interleave the policies so that any change in the room affects all of them:

```
auto, blend-medium, auto, blend-mild, auto, blend-strong   (x3)
```

- Add one `off` run per scenario.

Commands:

```bash
sudo sh run.sh --csv run-<scenario>-<policy>-<n>.csv          # Linux
```

```powershell
$env:BLUECASTER_LOG = "info,bt_host::afh=debug,bluecaster_core::adapter=debug"
bluecaster-core.exe --cli --remote-sink auto -c ldac --test-tone --duration 600 --afh blend-medium
```

Scenarios (each with all policies):

| | PC Wi-Fi | Other 2.4 GHz traffic | What it tests |
|:--|:--|:--|:--|
| A | 2.4 GHz, busy (a download or video on the PC) | none | Blend does no harm compared with Auto |
| B | 5 GHz | another device streaming video on a 2.4 GHz access point 1-3 m away | where Auto does nothing and Blend should help |
| C | 5 GHz or off | quiet 2.4 GHz | Blend leaves a clean band alone |
| D | 5 GHz | a loud but idle 2.4 GHz access point (the 2026-10-17 case) | Blend does not repeat that mistake |

**Scan-only control** (scenario B): run Auto and press **Diagnostics > Radio > Scan**
by hand every 2 minutes. If gaps also cluster at the scan times here,
the cost comes from the scan interval, not the classification.

### Reading the results

For each scenario and policy, take the mean and range over the 3 runs (minutes
2-10) of:

- gaps over 40 ms per minute
- dropouts per minute

A strictness is worth keeping if all of these hold:

- no worse than Auto (within the run-to-run range) in A, C and D
- clearly better in B (say a third fewer gaps)
- no more dropouts anywhere

If none qualifies, tune before measuring again. The knobs, all in `afh.rs`:

- the thresholds and floors (`Strictness`)
- `WIFI_QUIET_DBM` / `WIFI_LOUD_DBM`
- the history length (`HISTORY_OBSERVATIONS`)
- the even weighting of the two signals in `channel_scores`

The scan interval is in `adapter.rs`.

{: .note }
Even after a good result, Blend stays in developer mode until more than one
adapter and more than one location agree.
