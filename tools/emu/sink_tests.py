"""run_test.py --sink: the A2DP sink tool (developer mode) end to end.

A simulated phone (emu_phone.py) finds BlueCaster by an inquiry, pairs,
configures one of the tool's sink endpoints and sends a stream; BlueCaster
decodes it into a WAV file (bluecaster-core --cli --a2dp-sink --sink-output).
The phone sends what BlueCaster's own source sent to the virtual headset in
a codec case run first (its sink.pklg): the decoded audio must be the test
tone again (1 kHz left, 1.5 kHz right) for the whole stream.

Cases:
  <codec>        one per codec the tool decodes
  aptxhd-lead    aptX HD with a 0x00 byte before the frames of each packet,
                 as a USB dongle sends it
  volume         SBC, the phone sets an absolute volume over AVRCP midway:
                 the audio after it is quieter by the tool's volume curve
  concurrent     BlueCaster streams SBC to the virtual headset while the
                 phone sends AAC to the tool: both directions carry the tone
                 for the whole case
  b2b-<codec>    BlueCaster to BlueCaster: a second core on the same virtual
                 link with the tool on, the first streams to it
  relay          Bluetooth receive (-m bluetooth): the phone sends SBC to the
                 tool, BlueCaster streams what it receives as SBC to the
                 virtual headset: the tone at the headset for the whole time
                 the phone sends
  relay-codec    the same, the phone sends AAC (another codec than the
                 headset's)
  relay-rate     the same, the phone sends 48 kHz, the headset gets 44.1 kHz
  relay-auracast the phone sends SBC, BlueCaster broadcasts it (Auracast,
                 stereo) to the LE Audio emulator's broadcast sink: every BIS
                 gets its SDUs, and while the phone sends, a left and a right
                 BIS carry different audio (silence would be the same)
  opus-not-default
                 a phone that prefers Google's Opus, then aptX HD: the tool
                 does not offer Opus by default, the phone streams aptX HD
  opus-chosen    the same phone with Opus chosen (--sink-codecs): Opus
  pc-link        PC audio link (developer mode): a second core sends the
                 test tone over UDP on 127.0.0.1 (--pc-link-send, no
                 Bluetooth), BlueCaster streams what it receives (-m
                 pc_link) as SBC to the virtual headset: the tone at the
                 headset for the whole stream
  pc-link-paired the same with a real pairing, each core in its own
                 settings folder: the receiving core opens pairing
                 (--pc-link-pairing), the sending core pairs with the code
                 from its output and sends; sent again without the code
                 (the stored pairing); its keys deleted, it does not send;
                 a PC the receiving core does not know is never answered.
                 The tone at the headset while each paired sender sent,
                 none after
Cases with Google's Opus pass --sink-codecs with it (not offered by default).

The tool on a second adapter (a process of its own on a second virtual
controller, --sink-hci-tcp), beside BlueCaster streaming SBC to the virtual
headset on the first:
  adapter2         the phone sends AAC to the second adapter: both
                   directions carry the tone for the whole case; the second
                   adapter's process ends with the core
  adapter2-cycles  sink.start / sink.stop three times over the IPC pipe:
                   each start one process, each stop none left
  adapter2-kill    the second adapter's process is ended mid-stream: the
                   core reports the tool off and its headset stream goes on
  adapter2-exit    the core is ended by force: the second adapter's process
                   ends too
  relay-adapter2   Bluetooth receive with the tool on the second adapter: the
                   phone sends AAC there, the core streams what it receives
                   as SBC to the headset on the first: the tone at the
                   headset for the whole time the phone sends
  relay-auracast-adapter2
                   relay-auracast with the tool on a second virtual controller
                   of the LE Audio emulator
  adapter2-diag    adapter2 with Diagnostics' link samples (diag.subscribe
                   over --ipc): each carries the tool's reception (bit rate,
                   counters, buffer, the source's link and its air time,
                   not counted for the headphones' adapter); the radio
                   readings of the source's link arrive over the second
                   adapter's pipe
  diag             the same with the tool on the headphones' adapter
                   (concurrent): its air time counted for that adapter
"""

import copy
import glob
import json
import os
import re
import shutil
import socket
import struct
import subprocess
import threading
import time

import emu_phone

# Sink case -> the codec case of run_test.py whose stream the phone replays,
# and the start of the codec description BlueCaster reports
CODEC_CASES = {
    'sbc': ('sbc', 'SBC, '),
    'sbcxq': ('sbcxq', 'SBC, '),
    'aac': ('aac', 'AAC, '),
    'aptx': ('aptx', 'aptX, '),
    'aptxhd': ('aptxhd', 'aptX HD, '),
    'aptxll': ('aptxll', 'aptX Low Latency, '),
    'faststream': ('faststream', 'FastStream, '),
    'opus': ('opus', 'Opus, '),
    'opus05': ('opus05', 'Opus 05, '),
    'ssc': ('ssc', 'SSC, 48 kHz, 24-bit'),
    'ssc-44k': ('ssc-44k', 'SSC, 44.1 kHz, 16-bit'),
    # A USB aptX HD dongle (found on real hardware): a 0x00 byte between the
    # RTP header and the frames of every packet
    'aptxhd-lead': ('aptxhd', 'aptX HD, '),
}
# Google's Opus is offered only when chosen: the cases that use it
WITH_OPUS = ['--sink-codecs', 'sbc,aac,aptx,aptxhd,aptxll,faststream,opus,opus05,ssc']
# A phone whose codec order is Opus, then aptX HD: the tool's further
# arguments, the codec it ends on, whether the phone falls back
PREFER_OPUS_CASES = {
    'opus-not-default': ([], 'aptX HD, ', True),
    'opus-chosen': (WITH_OPUS, 'Opus, ', False),
}
# The tool's line of the endpoints it offers
OFFERED = re.compile(r'A2DP sink: on, discoverable for \d+ s, \d+ of \d+ endpoint\(s\): (.*)$', re.M)
# Cases whose phone sends that byte (emu_sink.py --phone-lead-byte)
LEAD_BYTE_CASES = {'aptxhd-lead'}
# BlueCaster to BlueCaster: the codec the first one streams (-c), and the
# description the second one reports
B2B_CASES = {
    'b2b-sbc': ('sbc', 'SBC, '),
    'b2b-opus': ('opus', 'Opus, '),
    'b2b-aptxhd': ('aptxhd', 'aptX HD, '),
}
# The phone's clock off by this much (ppm): the playout corrects it without
# clicks (the WAV written as an output plays it, BLUECASTER_SINK_PACED_WAV)
CLOCK_CASES = {'clock-fast': 500.0, 'clock-slow': -500.0}
# Bluetooth receive: the codec case the phone replays, the headset's codec
# (-c) and BlueCaster's further arguments
RELAY_CASES = {
    'relay': ('sbc', 'sbc', [], 'SBC, '),
    'relay-codec': ('aac', 'sbc', [], 'AAC, '),
    'relay-rate': ('sbc', 'sbc', ['--rate', '44100'], 'SBC, '),
}
RECEIVE_STOPPED = re.compile(r'audio source: Bluetooth receive stopped: (\d+) underruns, (\d+) frames dropped')
ADAPTER2_CASES = ['adapter2', 'adapter2-cycles', 'adapter2-kill', 'adapter2-exit', 'relay-adapter2', 'adapter2-diag',
                  'diag']
# Link samples Diagnostics' check reads while the phone sends (4 a second)
DIAG_SECONDS = 5
CASES = (list(CODEC_CASES) + ['volume', 'concurrent'] + list(B2B_CASES) + list(CLOCK_CASES) + ADAPTER2_CASES
         + list(RELAY_CASES) + ['relay-auracast', 'relay-auracast-adapter2'] + list(PREFER_OPUS_CASES)
         + ['pc-link', 'pc-link-paired'])
# The core's line once the tool runs on the second adapter, with its process
CHILD_LINE = re.compile(r'^sink: on, discoverable, second adapter process (\d+)$', re.M)
# How long the second adapter's process may take to end after a stop
CHILD_END_S = 8
VOLUME = 64
# The tool's volume curve (crates/core/src/sink.rs): (v / 127)^2
VOLUME_GAIN = (VOLUME / 127) ** 2
TOTALS = re.compile(r'^sink: totals: codec (.*), (\d+) packets, (\d+) lost, (\d+) errors, (\d+) late$', re.M)
# The end of a stream may lack the tone: the replay's last packets, and
# the codec's tail
MAX_END_GAP_S = 0.6


def replay_for(rt, args, case, codec_case, port):
    """The replay of `codec_case`'s stream: that codec case runs first (into
    <out>/sink-src/<sink case>/<codec case>: each sink case its own folder,
    so cases of one codec running side by side do not share one) and its
    virtual headset's capture is read"""
    src_args = copy.copy(args)
    src_args.out = os.path.join(args.out, 'sink-src', case)
    failures, _ = rt.run_codec(src_args, codec_case, port)
    if failures:
        return None, [f'the codec case {codec_case} that makes the stream failed: {failures[0]}']
    capture = os.path.join(src_args.out, codec_case, 'sink.pklg')
    replay = emu_phone.extract_replay(capture)
    path = os.path.join(src_args.out, codec_case, 'replay.json')
    with open(path, 'w', encoding='utf-8') as f:
        json.dump(replay, f)
    return path, []


def replay_seconds(path):
    with open(path, encoding='utf-8') as f:
        packets = json.load(f)['packets']
    return packets[-1][0] if packets else 0.0, len(packets)


def check_sink(rt, out, log_text, sink_log, expected_codec, packets, wav, tones=None):
    """The checks of the tool's side: the phone finished, every packet
    arrived and decoded without loss or error, the tone over the whole WAV"""
    failures, detail = [], ''
    if 'phone: done' not in sink_log:
        last = [line for line in sink_log.splitlines() if line.startswith('phone:')][-1:] or ['no phone line']
        failures.append(f'the phone did not finish: {last[0]}')
    if 'phone: found BlueCaster, class of device 0x240414' not in sink_log:
        failures.append('the phone did not find BlueCaster by an inquiry with the rendering class of device')
    m = TOTALS.search(log_text)
    if not m:
        return failures + ['no "sink: totals" line in bluecaster.log'], detail
    codec, got, lost, errors, late = m.group(1), int(m.group(2)), int(m.group(3)), int(m.group(4)), int(m.group(5))
    if not codec.startswith(expected_codec):
        failures.append(f'codec "{codec}", expected "{expected_codec}..."')
    if packets is not None and got != packets:
        failures.append(f'{got} packets decoded, the phone sent {packets}')
    if lost or errors:
        failures.append(f'{lost} lost, {errors} decoder errors')
    detail = f'{codec}: {got} packets, {lost} lost, {errors} errors, {late} late'
    if not os.path.exists(wav):
        return failures + ['no WAV written'], detail
    ok, notes = rt.tone_check_stream(wav, tones or tuple((t,) for t in rt.TONES), max_end_gap=MAX_END_GAP_S)
    detail += f' | {notes}'
    if not ok:
        failures.append(f'tone: {notes}')
    return failures, detail


def start_core(rt, args, out, env, cmd, name='bluecaster'):
    log = open(os.path.join(out, f'{name}.log'), 'w', encoding='utf-8', errors='replace')
    return subprocess.Popen([args.bluecaster] + cmd, stdout=log, stderr=subprocess.STDOUT, env=env), log


def run_sink_case(rt, args, case, port):
    out = os.path.join(args.out, 'sink-' + case)
    shutil.rmtree(out, ignore_errors=True)
    os.makedirs(out)
    if case in B2B_CASES:
        return run_b2b(rt, args, case, out, port)
    if case in ADAPTER2_CASES:
        return run_adapter2(rt, args, case, out, port)
    if case == 'concurrent':
        return run_concurrent(rt, args, out, port)
    if case in CLOCK_CASES:
        return run_clock(rt, args, case, out, port)
    if case in RELAY_CASES:
        return run_relay(rt, args, case, out, port)
    if case in ('relay-auracast', 'relay-auracast-adapter2'):
        return run_relay_auracast(rt, args, out, port, adapter2=case.endswith('-adapter2'))
    if case == 'pc-link':
        return run_pc_link(rt, args, out, port)
    if case == 'pc-link-paired':
        return run_pc_link_paired(rt, args, out, port)
    core_extra, fallback = [], None
    if case in PREFER_OPUS_CASES:
        core_extra, expected, falls_back = PREFER_OPUS_CASES[case]
        replay, failures = replay_for(rt, args, case, 'opus', port)
        if not failures:
            fallback, failures = replay_for(rt, args, case, 'aptxhd', port)
        # The stream the phone ends up sending
        codec_case = 'aptxhd' if falls_back else 'opus'
    else:
        codec_case, expected = CODEC_CASES['sbc' if case == 'volume' else case]
        replay, failures = replay_for(rt, args, case, codec_case, port)
        if codec_case == 'opus':
            core_extra = WITH_OPUS
    if failures:
        return failures, ''
    seconds, packets = replay_seconds(fallback if fallback and falls_back else replay)
    wav = os.path.join(out, 'sink-out.wav')
    port = rt.free_port(port)
    extra = ['--phone', replay, '--phone-delay', '0', '--phone-capture', os.path.join(out, 'phone.pklg')]
    if fallback:
        extra += ['--phone-fallback', fallback]
    if case == 'volume':
        extra += ['--phone-volume-at', str(seconds / 2)]
    if case in LEAD_BYTE_CASES:
        extra.append('--phone-lead-byte')
    sink = rt.start_sink(port, os.path.join(out, 'sink.pklg'), os.path.join(out, 'sink.log'), extra=extra)
    try:
        env = dict(os.environ, BLUECASTER_CONFIG_DIR=os.path.join(out, 'config'))
        cmd = ['--cli', '--hci-tcp', f'127.0.0.1:{port}', '--a2dp-sink', '--sink-output', wav,
               '--duration', str(int(seconds + 2)), '--hci-capture-keep', 'audio',
               '--hci-capture', os.path.join(out, 'bluecaster.pklg')] + core_extra
        with open(os.path.join(out, 'bluecaster.log'), 'w', encoding='utf-8', errors='replace') as log:
            try:
                rc = subprocess.run([args.bluecaster] + cmd, stdout=log, stderr=subprocess.STDOUT, env=env,
                                    timeout=seconds + 90).returncode
            except subprocess.TimeoutExpired:
                rc = 'timeout'
    finally:
        time.sleep(0.5)
        sink.terminate()
        sink.wait(10)
    failures = [] if rc == 0 else [f'BlueCaster exited with {rc}']
    log_text = rt.read_text(os.path.join(out, 'bluecaster.log'))
    sink_log = rt.read_text(os.path.join(out, 'sink.log'))
    if case == 'volume':
        more, detail = check_volume(rt, log_text, sink_log, wav, packets)
        return failures + more, detail
    more, detail = check_sink(rt, out, log_text, sink_log, expected, packets, wav)
    if case in PREFER_OPUS_CASES:
        more += check_offered(log_text, sink_log, opus='opus' in ','.join(core_extra), falls_back=falls_back)
    elif codec_case != 'opus':
        more += check_offered(log_text, None, opus=False, falls_back=False)
    return failures + more, detail


def check_offered(log_text, sink_log, opus, falls_back):
    """The tool offered Google's Opus only when chosen (Opus 05 always), and
    a phone that prefers Opus fell back to its next codec only without it"""
    failures = []
    m = OFFERED.search(log_text)
    offered = m.group(1).split(', ') if m else []
    if not m:
        failures.append('no line of the endpoints the tool offers')
    elif ('Opus' in offered) != opus:
        failures.append(f'Opus {"offered" if not opus else "not offered"}: {m.group(1)}')
    elif 'Opus 05' not in offered:
        failures.append(f'Opus 05 not offered: {m.group(1)}')
    if sink_log is not None and ('trying the next one' in sink_log) != falls_back:
        failures.append('the phone fell back to aptX HD' if not falls_back else 'the phone did not fall back')
    return failures


def check_volume(rt, log_text, sink_log, wav, packets):
    """The phone's absolute volume reached the tool and lowered the audio
    after it: the tone at full level in the first quarter, at the volume
    curve's level in the last quarter"""
    failures = []
    if f'phone: volume {VOLUME} set' not in sink_log:
        failures.append('the phone did not set the volume')
    if f'A2DP sink: the source set the volume to {VOLUME}' not in log_text:
        failures.append('BlueCaster did not take the volume')
    m = TOTALS.search(log_text)
    if not m or int(m.group(2)) != packets:
        failures.append(f'not every packet arrived ({m.group(2) if m else "no totals"} of {packets})')
    rate, channels = rt.read_wav(wav) if os.path.exists(wav) else (0, [[]])
    if len(channels) != 2 or len(channels[0]) < rate * 2:
        return failures + ['no stereo WAV of 2 s or more'], ''
    n, notes = len(channels[0]), []
    for name, start, gain in (('first quarter', n // 8, 1.0), ('last quarter', n * 6 // 8, VOLUME_GAIN)):
        expected = tuple(((f, a * gain),) for f, a in rt.TONES)
        for xs, exp in zip(channels, expected):
            ok, block = rt.tone_block(xs[start:start + rate // 2], rate, exp)
            notes.append(f'{name}: {block[0]}')
            if not ok:
                failures.append(f'{name}: {block[0]}, expected amp {exp[0][1]:.3f}')
    return failures, '; '.join(notes)


def run_concurrent(rt, args, out, port):
    """BlueCaster streams SBC to the virtual headset (run_test.py's own codec
    case, all of its checks) while the phone sends AAC to the tool on the
    same stack and adapter"""
    replay, failures = replay_for(rt, args, 'concurrent', 'aac', port)
    if failures:
        return failures, ''
    seconds, packets = replay_seconds(replay)
    wav = os.path.join(out, 'sink-out.wav')
    # The phone starts once the headset's stream runs (BlueCaster starts the
    # tool first, then connects the headset); the stream outlasts the
    # phone's by a few seconds
    delay = 4.0
    name = 'sink-concurrent'
    rt.NEGOTIATION[name] = ('sbc', ['--phone', replay, '--phone-delay', str(delay),
                                    '--phone-capture', os.path.join(out, 'phone.pklg')],
                            'sbc', ['--a2dp-sink', '--sink-output', wav])
    case_args = copy.copy(args)
    case_args.out = os.path.join(args.out, 'sink-concurrent-run')
    case_args.duration = int(delay + seconds + 4)
    try:
        failures, detail = rt.run_codec(case_args, name, port)
    finally:
        del rt.NEGOTIATION[name]
    run_out = os.path.join(case_args.out, name)
    # BlueCaster's own capture also holds the phone's configuration of the
    # tool's endpoint (a second accepted SET_CONFIGURATION, no media sent
    # with it): two streams on the sent side, the second one AAC
    if 'sent: 2 streams (expected 1)' in failures:
        failures.remove('sent: 2 streams (expected 1)')
        sent = rt.read_text(os.path.join(run_out, 'sent_report.txt'))
        if not re.search(r'=== Stream 2 .*\n  Configuration : AAC', sent):
            failures.append("sent: the second stream of the capture is not the phone's AAC configuration")
    failures = [f'headset: {f}' for f in failures]
    detail = f'headset: {detail}'
    # The headset's stream: the tone over all of it, not only its middle
    received = os.path.join(run_out, 'received.1.sbc.wav')
    if os.path.exists(received):
        ok, notes = rt.tone_check_stream(received, tuple((t,) for t in rt.TONES), max_end_gap=MAX_END_GAP_S)
        if not ok:
            failures.append(f'headset: tone over the whole stream: {notes}')
    else:
        failures.append('headset: no decoded WAV of the received side')
    log_text = rt.read_text(os.path.join(run_out, 'bluecaster.log'))
    sink_log = rt.read_text(os.path.join(run_out, 'sink.log'))
    more, sink_detail = check_sink(rt, run_out, log_text, sink_log, 'AAC, ', packets, wav)
    if 'A2DP sink: decoding' not in log_text:
        more.append('the tool decoded nothing')
    return failures + [f'phone: {f}' for f in more], f'{detail} || phone: {sink_detail}'


def tone_while_sent(rt, wav, seconds):
    """(failures, notes): the tone in every 100 ms block from the first one
    with it to the last one, over at least the phone's stream less a second
    (the start waits for the relay's buffer, the end may lose the tail)"""
    rate, channels = rt.read_wav(wav)
    if len(channels) != 2:
        return ['not a stereo WAV'], ''
    n = int(rate * rt.TONE_BLOCK_S)
    blocks = len(channels[0]) // n
    good = []
    for b in range(blocks):
        ok = all(rt.tone_block(xs[b * n:(b + 1) * n], rate, (t,))[0] for xs, t in zip(channels, rt.TONES))
        if ok:
            good.append(b)
    if not good:
        return ['no 100 ms block with the tone'], f'{rate} Hz, {blocks * rt.TONE_BLOCK_S:.1f} s'
    span = (good[-1] - good[0] + 1) * rt.TONE_BLOCK_S
    missing = (good[-1] - good[0] + 1) - len(good)
    notes = (f'{rate} Hz, tone from {good[0] * rt.TONE_BLOCK_S:.1f} s for {span:.1f} s, '
             f'{missing} block(s) without it in between')
    failures = []
    if missing:
        failures.append(f'{missing} 100 ms block(s) without the tone while the phone sent')
    if span < seconds - 1.0:
        failures.append(f'the tone for {span:.1f} s, the phone sent {seconds:.1f} s')
    return failures, notes


def relay_checks(rt, log_text, sink_log, expected_codec, packets):
    """The tool's side of a relay: every packet decoded, the audio taken by
    the stream's source and not played on the PC"""
    failures = []
    if 'phone: done' not in sink_log:
        failures.append('the phone did not finish')
    m = TOTALS.search(log_text)
    if not m:
        return failures + ['no "sink: totals" line'], ''
    codec, got, lost, errors = m.group(1), int(m.group(2)), int(m.group(3)), int(m.group(4))
    if not codec.startswith(expected_codec):
        failures.append(f'codec "{codec}", expected "{expected_codec}..."')
    if got != packets:
        failures.append(f'{got} packets decoded, the phone sent {packets}')
    if lost or errors:
        failures.append(f'{lost} lost, {errors} decoder errors')
    if 'audio source: Bluetooth receive at' not in log_text:
        failures.append('the stream did not open the Bluetooth receive source')
    detail = f'{codec}: {got} packets'
    r = RECEIVE_STOPPED.search(log_text)
    if r:
        detail += f', relay {r.group(1)} underruns, {r.group(2)} frames dropped'
        # One when the phone stops (the queue runs dry)
        if int(r.group(1)) > 1:
            failures.append(f'the relay ran dry {r.group(1)} times (1 expected, when the phone stops)')
    else:
        failures.append('no "Bluetooth receive stopped" line')
    return failures, detail


def run_relay(rt, args, case, out, port):
    """Bluetooth receive to the virtual headset: BlueCaster streams what
    the phone sends to the tool (-m bluetooth)"""
    replay_case, codec, extra, expected = RELAY_CASES[case]
    replay, failures = replay_for(rt, args, case, replay_case, port)
    if failures:
        return failures, ''
    seconds, packets = replay_seconds(replay)
    wav = os.path.join(out, 'sink-out.wav')
    # The headset's stream runs first (silence), the phone starts once it
    # does; the stream outlasts the phone's by a few seconds
    delay = 4.0
    name = 'sink-' + case
    rt.NEGOTIATION[name] = (codec, ['--phone', replay, '--phone-delay', str(delay),
                                    '--phone-capture', os.path.join(out, 'phone.pklg')],
                            codec, ['--a2dp-sink', '--sink-output', wav, '-m', 'bluetooth'] + extra)
    case_args = copy.copy(args)
    case_args.out = os.path.join(args.out, f'sink-{case}-run')
    case_args.duration = int(delay + seconds + 3)
    try:
        failures, detail = rt.run_codec(case_args, name, port)
    finally:
        del rt.NEGOTIATION[name]
    run_out = os.path.join(case_args.out, name)
    # The phone's configuration of the tool's endpoint is in BlueCaster's
    # capture too (see run_concurrent)
    if 'sent: 2 streams (expected 1)' in failures:
        failures.remove('sent: 2 streams (expected 1)')
    # Not in the middle of the stream only: checked below over the phone's
    # whole stream
    failures = [f for f in failures if not f.startswith('test tone not found')]
    failures = [f'headset: {f}' for f in failures]
    wavs = sorted(glob.glob(os.path.join(run_out, 'received*.wav')))
    if wavs:
        more, notes = tone_while_sent(rt, wavs[0], seconds)
        failures += [f'headset: {f}' for f in more]
        detail = f'headset: {detail.split(" | ")[0]} | {notes}'
        if '--rate' in extra and f'{extra[extra.index("--rate") + 1]} Hz' not in notes:
            failures.append(f'headset: not at {extra[extra.index("--rate") + 1]} Hz: {notes}')
    else:
        failures.append('headset: no decoded WAV of the received side')
    log_text = rt.read_text(os.path.join(run_out, 'bluecaster.log'))
    sink_log = rt.read_text(os.path.join(run_out, 'sink.log'))
    more, phone = relay_checks(rt, log_text, sink_log, expected, packets)
    if os.path.exists(wav) and os.path.getsize(wav) > 1000:
        more.append('the tool wrote its output WAV while relaying')
    return failures + [f'phone: {f}' for f in more], f'{detail} || phone: {phone}'


def run_relay_auracast(rt, args, out, port, adapter2=False):
    """Bluetooth receive to an Auracast broadcast: the phone sends SBC,
    BlueCaster broadcasts it (stereo) to the LE Audio emulator's broadcast
    sink. `adapter2`: the tool on a second virtual controller, in a process
    of its own"""
    import le_audio_tests.auracast as auracast
    name = 'relay-auracast' + ('-adapter2' if adapter2 else '')
    replay, failures = replay_for(rt, args, name, 'sbc', port)
    if failures:
        return failures, ''
    seconds, packets = replay_seconds(replay)
    wav = os.path.join(out, 'sink-out.wav')
    case = next(c for c in auracast.CASES if c.name == 'stereo')
    delay = 2.0
    # The SDU each BIS logs a digest of: well inside the phone's stream
    digest_s = delay + 2.0 + seconds / 2
    port = rt.free_port(port)
    emu_extra, core_extra = [], []
    if adapter2:
        port2 = rt.free_port(port + 1)
        emu_extra = ['--second-port', str(port2), '--phone-to-second']
        core_extra = ['--sink-hci-tcp', f'127.0.0.1:{port2}']
    sink = rt.start_sink(port, os.path.join(out, 'sink.pklg'), os.path.join(out, 'sink.log'), 'emu_le_audio_sink.py',
                         ['--layout', 'auracast', '--log-level', 'INFO', '--phone', replay,
                          '--phone-delay', str(delay), '--phone-capture', os.path.join(out, 'phone.pklg'),
                          '--digest-seq', str(int(digest_s * 100))] + emu_extra)
    duration = int(delay + seconds + 4)
    try:
        env = dict(os.environ, BLUECASTER_CONFIG_DIR=os.path.join(out, 'config'),
                   BLUECASTER_INSTANCE=f'emu-relay-{port}')
        os.makedirs(env['BLUECASTER_CONFIG_DIR'], exist_ok=True)
        with open(os.path.join(env['BLUECASTER_CONFIG_DIR'], 'settings.json'), 'w', encoding='utf-8') as f:
            json.dump({'debug_mode': True, 'le_audio_experimental': True}, f)
        for knob in ('BLUECASTER_AURACAST_RTN', 'BLUECASTER_AURACAST_LATENCY_MS'):
            env.pop(knob, None)
        cmd = [args.bluecaster, '--cli', '--hci-tcp', f'127.0.0.1:{port}', '--auracast', auracast.NAME,
               '-m', 'bluetooth', '--a2dp-sink', '--sink-output', wav, '--duration', str(duration),
               '--hci-capture-keep', 'audio', '--hci-capture', os.path.join(out, 'bluecaster.pklg')] + core_extra
        with open(os.path.join(out, 'bluecaster.log'), 'w', encoding='utf-8', errors='replace') as log:
            try:
                rc = subprocess.run(cmd, stdout=log, stderr=subprocess.STDOUT, env=env,
                                    timeout=duration + 120).returncode
            except subprocess.TimeoutExpired:
                rc = 'timeout'
        time.sleep(0.5)
    finally:
        sink.terminate()
        sink.wait(10)
    failures = [] if rc == 0 else [f'BlueCaster exited with {rc}']
    sink_log = rt.read_text(os.path.join(out, 'sink.log'))
    log_text = rt.read_text(os.path.join(out, 'bluecaster.log'))
    more, detail = auracast.check(case, sink_log, log_text, duration)
    failures += [f'broadcast: {f}' for f in more]
    more, phone = relay_checks(rt, log_text, sink_log, 'SBC, ', packets)
    if adapter2 and not CHILD_LINE.search(log_text):
        more.append('the tool did not start on the second adapter')
    return failures + [f'phone: {f}' for f in more], f'broadcast: {detail} || phone: {phone}'


def run_b2b(rt, args, case, out, port):
    """Two BlueCaster cores on one virtual link: the second with the tool on,
    the first streaming the test tone to it"""
    codec, expected = B2B_CASES[case]
    port = rt.free_port(port)
    port2 = rt.free_port(port + 1)
    sink = rt.start_sink(port, os.path.join(out, 'sink.pklg'), os.path.join(out, 'sink.log'),
                         extra=['--second-port', str(port2)])
    receiver = None
    wav = os.path.join(out, 'sink-out.wav')
    try:
        env2 = dict(os.environ, BLUECASTER_CONFIG_DIR=os.path.join(out, 'config-receiver'),
                    BLUECASTER_INSTANCE=f'emu-b2b-{port2}')
        receiver, receiver_log = start_core(rt, args, out, env2, [
            '--cli', '--hci-tcp', f'127.0.0.1:{port2}', '--a2dp-sink', '--sink-output', wav,
            '--duration', str(args.duration + 1), '--hci-capture-keep', 'audio',
            '--hci-capture', os.path.join(out, 'receiver.pklg')] + (WITH_OPUS if codec == 'opus' else []),
            name='receiver')
        deadline = time.time() + 20
        while 'sink: on' not in rt.read_text(os.path.join(out, 'receiver.log')) and time.time() < deadline:
            time.sleep(0.2)
        env = dict(os.environ, BLUECASTER_CONFIG_DIR=os.path.join(out, 'config-sender'),
                   BLUECASTER_INSTANCE=f'emu-b2b-{port}')
        with open(os.path.join(out, 'sender.log'), 'w', encoding='utf-8', errors='replace') as log:
            try:
                rc = subprocess.run(
                    [args.bluecaster, '--cli', '--hci-tcp', f'127.0.0.1:{port}', '-d', '00:A2:D0:00:00:04',
                     '-c', codec, '--test-tone', '--duration', str(args.duration), '--hci-capture-keep', 'audio',
                     '--hci-capture', os.path.join(out, 'sender.pklg')],
                    stdout=log, stderr=subprocess.STDOUT, env=env, timeout=args.duration + 90).returncode
            except subprocess.TimeoutExpired:
                rc = 'timeout'
        try:
            receiver.wait(30)
        except subprocess.TimeoutExpired:
            receiver.kill()
        receiver_log.close()
    finally:
        if receiver and receiver.poll() is None:
            receiver.kill()
        sink.terminate()
        sink.wait(10)
    failures = [] if rc == 0 else [f'the sending BlueCaster exited with {rc}']
    sender = rt.read_text(os.path.join(out, 'sender.log'))
    if '[Streaming]' not in sender:
        failures.append('the sending BlueCaster never streamed')
    log_text = rt.read_text(os.path.join(out, 'receiver.log'))
    m = TOTALS.search(log_text)
    sent = re.search(r'Sent (\d+) media packets', sender)
    packets = None
    if m and sent and int(m.group(2)) + 5 < int(sent.group(1)):
        failures.append(f'{m.group(2)} packets decoded of {sent.group(1)} sent')
    # No phone here: its lines are not expected
    sink_log = 'phone: done\nphone: found BlueCaster, class of device 0x240414\n'
    more, detail = check_sink(rt, out, log_text, sink_log, expected, packets, wav)
    return failures + more, detail


PC_LINK_STOPPED = re.compile(r'audio source: PC audio link stopped: (\d+) underruns, (\d+) frames dropped')


def free_udp_port():
    with socket.socket(socket.AF_INET, socket.SOCK_DGRAM) as s:
        s.bind(('127.0.0.1', 0))
        return s.getsockname()[1]


def run_pc_link(rt, args, out, port):
    """PC audio link: a second core sends the test tone over UDP (no
    Bluetooth), the first streams what it receives to the virtual headset"""
    udp = free_udp_port()
    # The cores' test pairing in place of pairing them: the same key on both
    key = os.urandom(32).hex()
    name = 'sink-pc-link'
    # The sending core runs from before the headset's stream to after it
    duration = args.duration + 4
    env = dict(os.environ, BLUECASTER_CONFIG_DIR=os.path.join(out, 'config-sender'),
               BLUECASTER_INSTANCE=f'emu-pc-link-{port}')
    rt.NEGOTIATION[name] = ('sbc', [], 'sbc', ['-m', 'pc_link', '--pc-link-port', str(udp), '--pc-link-key', key])
    rt.OWN_INSTANCE.add(name)
    case_args = copy.copy(args)
    case_args.out = os.path.join(args.out, 'sink-pc-link-run')
    receiver_log = os.path.join(case_args.out, name, 'bluecaster.log')
    started = {}

    # The sending core starts once the receiving core's stream reads the
    # link: before that, the receiving core would play what arrives on this
    # PC's default output
    def start_sender():
        deadline = time.monotonic() + 120
        while 'audio source: PC audio link at' not in rt.read_text(receiver_log):
            if started.get('give_up') or time.monotonic() >= deadline:
                return
            time.sleep(0.05)
        started['core'] = start_core(rt, args, out, env, [
            '--cli', '--pc-link-send', '127.0.0.1', '--pc-link-port', str(udp), '--pc-link-key', key, '--test-tone',
            '--duration', str(duration + 20)], name='sender')
    waiter = threading.Thread(target=start_sender, daemon=True)
    waiter.start()
    try:
        failures, detail = rt.run_codec(case_args, name, port)
    finally:
        del rt.NEGOTIATION[name]
        rt.OWN_INSTANCE.discard(name)
        started['give_up'] = True
        waiter.join(10)
        # Ctrl+C is not for a child here: ended by its id once the stream is checked
        if 'core' in started:
            sender, sender_log = started['core']
            if sender.poll() is None:
                sender.kill()
            sender.wait(10)
            sender_log.close()
    run_out = os.path.join(case_args.out, name)
    failures = [f'headset: {f}' for f in failures if not f.startswith('test tone not found')]
    wavs = sorted(glob.glob(os.path.join(run_out, 'received*.wav')))
    if wavs:
        # The stream's start waits for the link's buffer (80 ms)
        more, notes = tone_while_sent(rt, wavs[0], args.duration - 0.5)
        failures += [f'headset: {f}' for f in more]
        detail = f'headset: {detail.split(" | ")[0]} | {notes}'
    else:
        failures.append('headset: no decoded WAV of the received side')
    log_text = rt.read_text(os.path.join(run_out, 'bluecaster.log'))
    if 'pc link: listening on UDP port' not in log_text:
        failures.append('the receiving core did not listen')
    if 'audio source: PC audio link at' not in log_text:
        failures.append('the stream did not open the PC audio link source')
    r = PC_LINK_STOPPED.search(log_text)
    if r:
        detail += f' || link: {r.group(1)} underruns, {r.group(2)} frames dropped'
        if int(r.group(1)) > 0:
            failures.append(f'the link ran dry {r.group(1)} times while the sender sent')
    else:
        failures.append('no "PC audio link stopped" line')
    sent = rt.read_text(os.path.join(out, 'sender.log'))
    if 'pc link: sending, answered true' not in sent:
        failures.append('sender: the receiving core never answered')
    if 'error' in ''.join(re.findall(r'^pc link: .*$', sent, re.M)):
        failures.append('sender: an error state')
    return failures, detail


PAIRING_CODE = re.compile(r'^pc link: pairing code (\d{6}) for', re.M)
SENDER_TOTALS = re.compile(r'^pc link: totals: (\d+) packets, (\d+) lost, answered (\w+)', re.M)


def tone_runs(rt, wav):
    """The stretches (start s, length s) of 100 ms blocks with the tone on
    both channels, and the WAV's length"""
    rate, channels = rt.read_wav(wav)
    n = int(rate * rt.TONE_BLOCK_S)
    blocks = len(channels[0]) // n
    runs, start = [], None
    for b in range(blocks + 1):
        ok = b < blocks and all(rt.tone_block(xs[b * n:(b + 1) * n], rate, (t,))[0]
                                for xs, t in zip(channels, rt.TONES))
        if ok and start is None:
            start = b
        elif not ok and start is not None:
            runs.append((start * rt.TONE_BLOCK_S, (b - start) * rt.TONE_BLOCK_S))
            start = None
    return runs, blocks * rt.TONE_BLOCK_S


def run_pc_link_paired(rt, args, out, port):
    """PC audio link with a real pairing: two cores, each with its own
    settings folder; the sending core pairs with the receiving core's code,
    sends again from the stored pairing, and is refused once unknown"""
    import threading
    udp = free_udp_port()
    name = 'sink-pc-link-paired'
    # How long each sender sends (s): paired with the code, from the stored
    # pairing, a PC the receiving core does not know
    first, second, unknown = 10, 8, 7
    case_args = copy.copy(args)
    case_args.out = os.path.join(args.out, 'sink-pc-link-paired-run')
    case_args.duration = first + second + unknown + 14
    run_out = os.path.join(case_args.out, name)
    shutil.rmtree(run_out, ignore_errors=True)
    receiver_log = os.path.join(run_out, 'bluecaster.log')
    config = os.path.join(out, 'config-sender')
    env = dict(os.environ, BLUECASTER_CONFIG_DIR=config, BLUECASTER_INSTANCE=f'emu-pc-link-paired-{port}')
    steps = {}

    def sender(tag, extra, seconds):
        process, log = start_core(rt, args, out, env, [
            '--cli', '--pc-link-send', '127.0.0.1', '--pc-link-port', str(udp), '--test-tone',
            '--duration', str(seconds)] + extra, name=f'sender-{tag}')
        try:
            rc = process.wait(seconds + 30)
        except subprocess.TimeoutExpired:
            process.kill()
            process.wait(10)
            rc = 'timeout'
        log.close()
        steps[tag] = (rc, rt.read_text(os.path.join(out, f'sender-{tag}.log')))

    def wait_for_code():
        """The code, once the stream reads the link too (before it, a
        sender's audio would play on this PC's default output). The code is
        printed some ms before the stream opens: both are waited for."""
        until = time.monotonic() + 60
        while time.monotonic() < until:
            text = rt.read_text(receiver_log)
            m = PAIRING_CODE.search(text)
            if m and 'audio source: PC audio link at' in text:
                return m.group(1)
            time.sleep(0.1)
        return None

    def phases():
        try:
            run_phases()
        except Exception as e:  # noqa: BLE001 (the case fails with it)
            import traceback
            steps['error'] = f'{type(e).__name__}: {e}'
            traceback.print_exc()

    def run_phases():
        code = wait_for_code()
        if not code:
            return
        steps['code'] = True
        sender('paired', ['--pc-link-pair', code], first)
        sender('stored', [], second)
        # Its keys (and its id) gone: the settings still list the PC
        shutil.rmtree(os.path.join(config, 'pairing'), ignore_errors=True)
        sender('no-keys', [], 3)
        # A PC the receiving core never paired with (the test pairing's id)
        sender('unknown', ['--pc-link-key', os.urandom(32).hex()], unknown)

    thread = threading.Thread(target=phases, daemon=True)
    rt.NEGOTIATION[name] = ('sbc', [], 'sbc', ['-m', 'pc_link', '--pc-link-port', str(udp), '--pc-link-pairing'])
    rt.OWN_INSTANCE.add(name)
    thread.start()
    try:
        failures, detail = rt.run_codec(case_args, name, port)
    finally:
        del rt.NEGOTIATION[name]
        rt.OWN_INSTANCE.discard(name)
        thread.join(60)
    # The tone's gaps between the senders are checked below
    failures = [f'headset: {f}' for f in failures if not f.startswith(('test tone not found', 'tone'))]
    if thread.is_alive():
        failures.append('the senders were still running when the receiving core ended')
    if 'error' in steps:
        return failures + [f'the senders\' thread failed: {steps["error"]}'], detail
    if 'code' not in steps:
        return failures + ['no pairing code, or the stream never read the link, within 60 s (receiving core\'s log)'], detail
    notes = []
    for tag in ('paired', 'stored', 'unknown'):
        rc, text = steps.get(tag, ('missing', ''))
        m = SENDER_TOTALS.search(text)
        notes.append(f'{tag}: exit {rc}, ' + (f'{m.group(1)} packets, {m.group(2)} lost, answered {m.group(3)}'
                                               if m else 'no totals'))
        answered = 'pc link: sending, answered true' in text
        if tag != 'unknown' and (rc != 0 or not answered or not m or int(m.group(2))):
            failures.append(f'sender {tag}: exit {rc}, answered {answered}, totals {m and m.group(0)}')
        if tag == 'unknown' and answered:
            failures.append('a PC the receiving core does not know was answered')
    if 'pc link: paired' not in steps.get('paired', (0, ''))[1]:
        failures.append('sender paired: no "pc link: paired"')
    rc, text = steps.get('no-keys', ('missing', ''))
    notes.append(f'no-keys: exit {rc}')
    if rc != 2 or 'no PC paired in the settings folder' not in text:
        failures.append(f'sender without its keys: exit {rc}, expected 2 and "no PC paired"')
    wavs = sorted(glob.glob(os.path.join(run_out, 'received*.wav')))
    if not wavs:
        return failures + ['headset: no decoded WAV of the received side'], ' | '.join(notes)
    runs, length = tone_runs(rt, wavs[0])
    notes.append('tone ' + ', '.join(f'{s:.1f} s for {d:.1f} s' for s, d in runs) + f' of {length:.1f} s')
    # One stretch per paired sender (the first loses the stream's start),
    # nothing from the unknown one
    if len(runs) != 2 or runs[0][1] < first - 4 or runs[1][1] < second - 1.5:
        failures.append(f'headset: the tone in {len(runs)} stretch(es), expected 2 of about {first} and {second} s')
    log_text = rt.read_text(receiver_log)
    r = PC_LINK_STOPPED.search(log_text)
    notes.append(f'link: {r.group(1)} underruns, {r.group(2)} frames dropped' if r else 'no "PC audio link stopped"')
    return failures, ' | '.join(notes)


# ---- The tool on a second adapter --------------------------------------------

def core_children(pid):
    """Process ids of the running bluecaster-core.exe processes `pid`
    started (also once it ended: Windows keeps the parent's id)"""
    import ctypes
    from ctypes import wintypes

    class Entry(ctypes.Structure):
        _fields_ = [('dwSize', wintypes.DWORD), ('cntUsage', wintypes.DWORD), ('th32ProcessID', wintypes.DWORD),
                    ('th32DefaultHeapID', ctypes.c_size_t), ('th32ModuleID', wintypes.DWORD),
                    ('cntThreads', wintypes.DWORD), ('th32ParentProcessID', wintypes.DWORD),
                    ('pcPriClassBase', ctypes.c_long), ('dwFlags', wintypes.DWORD),
                    ('szExeFile', ctypes.c_wchar * 260)]
    k32 = ctypes.WinDLL('kernel32', use_last_error=True)
    k32.CreateToolhelp32Snapshot.restype = wintypes.HANDLE
    k32.CreateToolhelp32Snapshot.argtypes = [wintypes.DWORD, wintypes.DWORD]
    k32.Process32FirstW.argtypes = [wintypes.HANDLE, ctypes.POINTER(Entry)]
    k32.Process32NextW.argtypes = [wintypes.HANDLE, ctypes.POINTER(Entry)]
    k32.CloseHandle.argtypes = [wintypes.HANDLE]
    snap = k32.CreateToolhelp32Snapshot(0x2, 0)  # TH32CS_SNAPPROCESS
    found = []
    entry = Entry()
    entry.dwSize = ctypes.sizeof(Entry)
    ok = k32.Process32FirstW(snap, ctypes.byref(entry))
    while ok:
        if entry.th32ParentProcessID == pid and entry.szExeFile.lower() == 'bluecaster-core.exe':
            found.append(entry.th32ProcessID)
        ok = k32.Process32NextW(snap, ctypes.byref(entry))
    k32.CloseHandle(snap)
    return found


def wait_children(pid, count, timeout):
    """The processes of core_children(pid), once there are `count` of them
    or after `timeout` seconds"""
    deadline = time.time() + timeout
    while True:
        kids = core_children(pid)
        if len(kids) == count or time.time() > deadline:
            return kids
        time.sleep(0.2)


def wait_for(path, pattern, timeout):
    """The first match of `pattern` in the file, or None after `timeout`"""
    deadline = time.time() + timeout
    pattern = re.compile(pattern, re.M) if isinstance(pattern, str) else pattern
    while True:
        m = pattern.search(read_file(path))
        if m or time.time() > deadline:
            return m
        time.sleep(0.2)


def read_file(path):
    try:
        with open(path, encoding='utf-8', errors='replace') as f:
            return f.read()
    except OSError:
        return ''


def headset_checks(rt, args, out, notes):
    """The core's stream to the virtual headset: one SBC stream, decoded
    without problems, the tone over all of it"""
    text = subprocess.run([args.decoder, os.path.join(out, 'sink.pklg'), '-o', os.path.join(out, 'received'),
                           '--received'], capture_output=True, text=True, encoding='utf-8', errors='replace').stdout
    with open(os.path.join(out, 'received_report.txt'), 'w', encoding='utf-8') as f:
        f.write(text)
    r = rt.parse_report(text)
    failures = []
    if r['streams'] != 1:
        failures.append(f'headset: {r["streams"]} streams (expected 1)')
    if not (r['config'] or '').startswith('SBC'):
        failures.append(f'headset: configuration "{r["config"]}"')
    if not r['result_ok']:
        failures.extend(f'headset: {p}' for p in r['problems'] or ['bluecaster_decode reported problems'])
    if not r['wav'] or not os.path.exists(r['wav']):
        return failures + ['headset: no decoded WAV']
    ok, tone = rt.tone_check_stream(r['wav'], tuple((t,) for t in rt.TONES), max_end_gap=MAX_END_GAP_S)
    notes.append(f'headset: {r["packets"]} packets, {r["audio_s"]} s | {tone}')
    if not ok:
        failures.append(f'headset: tone over the whole stream: {tone}')
    return failures


def child_pid(log_path, timeout=40):
    m = wait_for(log_path, CHILD_LINE, timeout)
    return int(m.group(1)) if m else None


def drive_plain(rt, core, log_path, instance, out, notes):
    """The tool runs on the second adapter in one process of its own"""
    pid = child_pid(log_path)
    if pid is None:
        return ['no "second adapter process" line: the tool did not start on the second adapter']
    kids = core_children(core.pid)
    notes.append(f'second adapter process {"running" if kids == [pid] else kids}')
    return [] if kids == [pid] else [f'processes of the core {kids}, expected [{pid}]']


def drive_cycles(rt, core, log_path, instance, out, notes):
    """sink.start / sink.stop over the IPC pipe, three times, while the core
    streams to the headset"""
    if not wait_for(log_path, r'\[Streaming\]', 40):
        return ['the core never streamed to the headset']
    failures, pids = [], []
    with open(os.path.join(out, 'ipc.log'), 'w', encoding='utf-8') as log:
        c = rt.IpcClient(instance, 'emu-sink-adapter2/1', log)
        try:
            for i in range(1, 4):
                result, error = c.request('sink.start', {'output': '', 'adapter': 'second'}, timeout=60)
                if error or not result or not result.get('adapter'):
                    failures.append(f'start {i}: {error or result}')
                    break
                kids = wait_children(core.pid, 1, 5)
                if len(kids) != 1:
                    failures.append(f'start {i}: {len(kids)} processes of the second adapter')
                pids += kids
                time.sleep(2)
                status, _ = c.request('sink.status')
                if not status:
                    failures.append(f'start {i}: sink.status says off')
                c.request('sink.stop')
                t = time.time()
                kids = wait_children(core.pid, 0, CHILD_END_S)
                if kids:
                    failures.append(f'stop {i}: {len(kids)} process(es) of the second adapter left')
                status, _ = c.request('sink.status')
                if status:
                    failures.append(f'stop {i}: sink.status says on')
                notes.append(f'cycle {i}: ended in {time.time() - t:.1f} s')
                time.sleep(1)
        finally:
            c.close()
    if len(set(pids)) != len(pids):
        failures.append(f'the same process for two starts: {pids}')
    return failures


def drive_kill(rt, core, log_path, instance, out, notes):
    """The second adapter's process ended by force mid-stream: the core
    reports the tool off"""
    import signal
    pid = child_pid(log_path)
    if pid is None:
        return ['no "second adapter process" line: the tool did not start on the second adapter']
    if not wait_for(log_path, r'A2DP sink: decoding ', 40):
        return ['the tool decoded nothing before the kill']
    time.sleep(2)
    os.kill(pid, signal.SIGTERM)   # TerminateProcess
    t = time.time()
    failures = []
    with open(os.path.join(out, 'ipc.log'), 'w', encoding='utf-8') as log:
        c = rt.IpcClient(instance, 'emu-sink-adapter2/1', log)
        try:
            status = True
            while status and time.time() - t < 10:
                status, _ = c.request('sink.status')
                time.sleep(0.2)
        finally:
            c.close()
    if status:
        failures.append('sink.status still says on 10 s after the second adapter\'s process ended')
    else:
        notes.append(f'tool off {time.time() - t:.1f} s after the kill')
    if not wait_for(log_path, r'A2DP sink: decoding ended', 5):
        failures.append('no "decoding ended" line after the kill')
    return failures


def drive_exit(rt, core, log_path, instance, out, notes):
    """The core ended by force: the second adapter's process ends too"""
    pid = child_pid(log_path)
    if pid is None:
        return ['no "second adapter process" line: the tool did not start on the second adapter']
    time.sleep(3)
    core.kill()   # TerminateProcess, as a crash
    t = time.time()
    left = wait_children(core.pid, 0, CHILD_END_S)
    if left:
        return [f'the second adapter\'s process still runs {CHILD_END_S} s after the core ended']
    notes.append(f'second adapter process ended {time.time() - t:.1f} s after the core')
    return []


def drive_diag(rt, core, log_path, instance, out, notes, same_adapter):
    """Diagnostics' link samples while the phone sends: the tool's
    reception in each, its rates and counters, the source's link (RSSI and
    AFH as the virtual controller answers them, the same as the headphones'
    link's) and its air time, added to the headphones' adapter only on it"""
    if not wait_for(log_path, r'A2DP sink: decoding ', 60):
        return ['the tool decoded nothing']
    failures, samples = [], []
    with open(os.path.join(out, 'ipc.log'), 'w', encoding='utf-8') as log:
        c = rt.IpcClient(instance, 'emu-sink-diag/1', log)
        try:
            # Within the phone's stream (about 5 s from the decoder's line)
            _, error = c.request('diag.subscribe', {'logs': None, 'link': True})
            if error:
                return [f'diag.subscribe: {error}']
            deadline = time.time() + DIAG_SECONDS
            while time.time() < deadline:
                try:
                    v = c.event('link', deadline - time.time())
                except EOFError:
                    failures.append('the core closed the pipe while samples were read')
                    break
                if v is not None:
                    samples.append(v)
        finally:
            c.close()
    with open(os.path.join(out, 'link_samples.json'), 'w', encoding='utf-8') as f:
        json.dump(samples, f, indent=1)
    rx = [s['sink'] for s in samples if s.get('sink')]
    notes.append(f'{len(samples)} link samples, {len(rx)} with the reception')
    if len(samples) < DIAG_SECONDS * 2:
        failures.append(f'{len(samples)} link samples in {DIAG_SECONDS} s')
    if len(rx) != len(samples):
        failures.append(f'{len(samples) - len(rx)} link samples without the reception')
    if not rx:
        return failures
    moving = [k for k in rx if k['packets_per_second'] > 0]
    if len(moving) < len(rx) // 2:
        failures.append(f'packets arriving in {len(moving)} of {len(rx)} samples')
    if moving:
        kbps = sorted(k['bytes_per_second'] * 8 / 1000 for k in moving)[len(moving) // 2]
        pps = sorted(k['packets_per_second'] for k in moving)[len(moving) // 2]
        notes.append(f'reception: median {kbps:.0f} kbps, {pps:.1f} packets/s')
        if not 100 <= kbps <= 400:
            failures.append(f'received bit rate {kbps:.0f} kbps (AAC about 256)')
    if any(k['same_adapter'] != same_adapter for k in rx):
        failures.append(f'same_adapter not {same_adapter}')
    last = rx[-1]
    if last['packets'] <= 0 or last['lost'] or last['errors']:
        failures.append(f'counters: {last["packets"]} packets, {last["lost"]} lost, {last["errors"]} errors')
    air = [k for k in moving if k.get('airtime') is not None]
    if moving and len(air) != len(moving):
        failures.append(f'air time in {len(air)} of {len(moving)} samples with packets')
    if air:
        notes.append(f'air time {air[-1]["airtime"] * 100:.1f} % ({(air[-1].get("acl_packet") or {}).get("name")})')
        # Only on the headphones' adapter does the reception add to its air time
        both = [s for s in samples if s.get('sink') and s['packets_per_second'] > 0]
        notes.append(f'headphones\' air time {both[-1]["airtime"] * 100:.1f} %' if both else 'no headphones\' packets')
    # The source's link: whatever the virtual controller answers, as for the
    # headphones' link (both read the same way)
    rssi = [k['rssi'] for k in rx if k.get('rssi') is not None]
    afh = [k['afh_in_use'] for k in rx if k.get('afh_in_use') is not None]
    head_rssi = [s['rssi'] for s in samples if s.get('rssi') is not None]
    head_afh = [s['afh_in_use'] for s in samples if s.get('afh_in_use') is not None]
    notes.append(f'source link: RSSI {sorted(set(rssi)) or None}, AFH {sorted(set(afh)) or None}; '
                 f'headphones\' link: RSSI {sorted(set(head_rssi)) or None}, AFH {sorted(set(head_afh)) or None}')
    if head_rssi and not rssi:
        failures.append('no RSSI of the source\'s link, the headphones\' link has one')
    if head_afh and not afh:
        failures.append('no AFH reading of the source\'s link, the headphones\' link has one')
    return failures


def radio_reads(capture):
    """Read RSSI / Read AFH Channel Map commands in an HCI capture
    (PacketLogger): {connection handle: count}"""
    try:
        with open(capture, 'rb') as f:
            data = f.read()
    except OSError:
        return {}
    reads, i = {}, 0
    while i + 13 <= len(data):
        n = struct.unpack('>I', data[i:i + 4])[0]
        kind, p = data[i + 12], data[i + 13:i + 4 + n]
        i += 4 + n
        if kind == 0 and len(p) >= 5 and (p[0] | p[1] << 8) in (0x1405, 0x1406):
            handle = p[3] | (p[4] & 0x0F) << 8
            reads[handle] = reads.get(handle, 0) + 1
    return reads


def run_adapter2(rt, args, case, out, port):
    """The tool on a second virtual controller (--sink-hci-tcp, the core
    starts its process) beside the core's SBC stream to the virtual
    headset on the first (diag: on the headphones' controller)"""
    second = case != 'diag'
    phone = case in ('adapter2', 'adapter2-kill', 'relay-adapter2', 'adapter2-diag', 'diag')
    relay = case == 'relay-adapter2'
    replay, packets, seconds = None, None, 0.0
    if phone:
        replay, failures = replay_for(rt, args, case, 'aac', port)
        if failures:
            return failures, ''
        seconds, packets = replay_seconds(replay)
    delay = 4.0
    duration = int(delay + seconds + 4 + (DIAG_SECONDS if case.endswith('diag') else 0)) if phone else (30 if case == 'adapter2-cycles' else 20)
    port = rt.free_port(port)
    port2 = rt.free_port(port + 1)
    sink_extra = ['--second-port', str(port2)] if second else []
    if phone:
        sink_extra += ['--phone', replay, '--phone-delay', str(delay),
                       '--phone-capture', os.path.join(out, 'phone.pklg')]
        if second:
            sink_extra.append('--phone-to-second')
    sink = rt.start_sink(port, os.path.join(out, 'sink.pklg'), os.path.join(out, 'sink.log'), extra=sink_extra)
    config = os.path.join(out, 'config')
    os.makedirs(config)
    # sink.start is developer mode only
    with open(os.path.join(config, 'settings.json'), 'w', encoding='utf-8') as f:
        json.dump({'debug_mode': True}, f)
    instance = f'emu-a2-{port}'
    env = dict(os.environ, BLUECASTER_CONFIG_DIR=config, BLUECASTER_INSTANCE=instance)
    wav = os.path.join(out, 'sink-out.wav')
    cmd = ['--cli', '--hci-tcp', f'127.0.0.1:{port}', '-d', rt.SINK_ADDRESS, '-c', 'sbc', '--test-tone',
           '--duration', str(duration), '--hci-capture-keep', 'audio',
           '--hci-capture', os.path.join(out, 'bluecaster.pklg')]
    if second:
        cmd += ['--sink-hci-tcp', f'127.0.0.1:{port2}']
    if case != 'adapter2-cycles':
        cmd += ['--a2dp-sink', '--sink-output', wav]
    if case in ('adapter2-cycles', 'adapter2-kill', 'adapter2-diag', 'diag'):
        cmd += ['--ipc']
    if relay:
        # In place of --test-tone: what the tool receives
        cmd += ['-m', 'bluetooth']
    log_path = os.path.join(out, 'bluecaster.log')
    failures, notes = [], []
    core, log = start_core(rt, args, out, env, cmd)
    rc = None
    try:
        drive = {'adapter2': drive_plain, 'adapter2-cycles': drive_cycles, 'adapter2-kill': drive_kill,
                 'adapter2-exit': drive_exit, 'relay-adapter2': drive_plain,
                 'adapter2-diag': lambda *a: drive_plain(*a) + drive_diag(*a, same_adapter=False),
                 'diag': lambda *a: drive_diag(*a, same_adapter=True)}[case]
        try:
            failures += drive(rt, core, log_path, instance, out, notes)
        except Exception as e:  # the case fails, the processes are still cleaned up
            failures.append(f'driver: {e!r}')
        try:
            rc = core.wait(duration + 90)
        except subprocess.TimeoutExpired:
            rc = 'timeout'
    finally:
        if core.poll() is None:
            core.kill()
            core.wait(10)
        log.close()
        time.sleep(0.5)
        sink.terminate()
        sink.wait(10)
    # No process of the second adapter outlives the core
    left = wait_children(core.pid, 0, CHILD_END_S)
    if left:
        failures.append(f'{len(left)} process(es) of the second adapter still running after the core ended')
        for pid in left:
            try:
                os.kill(pid, 15)
            except OSError:
                pass
    if case == 'adapter2-exit':
        return failures, '; '.join(notes)
    if rc != 0:
        failures.append(f'BlueCaster exited with {rc}')
    headset = headset_checks(rt, args, out, notes)
    if relay:
        # Silence until the phone sends: the tone only while it does
        headset = [f for f in headset if not f.startswith('headset: tone over the whole stream')]
        wavs = sorted(glob.glob(os.path.join(out, 'received*.wav')))
        if wavs:
            more, tone = tone_while_sent(rt, wavs[0], seconds)
            headset += [f'headset: {f}' for f in more]
            notes.append(f'headset while the phone sent: {tone}')
    failures += headset
    log_text = rt.read_text(log_path)
    if 'A2DP sink: on, on the second adapter' not in log_text and case not in ('adapter2-cycles', 'diag'):
        failures.append('the tool did not start on the second adapter')
    if relay:
        more, detail = relay_checks(rt, log_text, rt.read_text(os.path.join(out, 'sink.log')), 'AAC, ', packets)
        if os.path.exists(wav) and os.path.getsize(wav) > 1000:
            more.append('the tool wrote its output WAV while relaying')
        failures += [f'phone: {f}' for f in more]
        notes.append(f'phone: {detail}')
    if case == 'diag':
        # The virtual controller answers neither reading (Unknown HCI
        # Command): what can be checked is that both links are read
        reads = radio_reads(os.path.join(out, 'bluecaster.pklg'))
        notes.append(f'RSSI/AFH reads per handle {reads}')
        if len(reads) < 2:
            failures.append(f"RSSI/AFH read on {len(reads)} link(s), expected the headphones' and the phone's")
    if case in ('adapter2', 'adapter2-diag', 'diag'):
        sink_log = rt.read_text(os.path.join(out, 'sink.log'))
        more, detail = check_sink(rt, out, log_text, sink_log, 'AAC, ', packets, wav)
        failures += [f'phone: {f}' for f in more]
        notes.append(f'phone: {detail}')
    return failures, '; '.join(notes)


def main(rt, args):
    wanted = args.sink or CASES
    unknown = [c for c in wanted if c not in CASES]
    if unknown:
        raise SystemExit(f'Unknown sink case(s) {unknown}; known: {CASES}')

    def one(index, case):
        print(f'--- sink {case} ...', flush=True)
        failures, detail = run_sink_case(rt, args, case, args.base_port + 600 + 3 * index)
        rt.print_result(failures, detail)
        return case, failures

    rt.finish(rt.run_cases(args, wanted, one, out_dir=lambda c: os.path.join(args.out, 'sink-' + c)),
              'A2DP sink cases', args)


# Seconds of the clock cases' stream: long enough for the correction to
# settle (it takes up an offset in about two minutes, on purpose slowly)
CLOCK_SECONDS = 150
STATS = re.compile(r'^sink: stats: .* drift ([+-]\d+) ppm', re.M)
# |x[n+1] - 2 x[n] + x[n-1]| (full scale 1) above which a sample is a click:
# the 1.5 kHz test tone's own is 0.019, a dropped or repeated sample's ~0.1
CLICK = 0.05


# A pause of the simulated phone itself longer than this (Python and Bumble
# on a busy PC) empties the playout's queue: what follows is an underrun, a
# discontinuity whatever the playout does, not a click of its correction
OUTAGE_S = 0.12
# Clicks within this of an underrun belong to it
OUTAGE_MARGIN_S = 0.5


def phone_outages(capture):
    """Seconds (from the first media packet) where the phone resumed after
    pausing longer than OUTAGE_S, from its capture"""
    with open(capture, 'rb') as f:
        d = f.read()
    pos, times = 0, []
    while pos + 13 <= len(d):
        length, sec, usec, kind = struct.unpack('>IIIB', d[pos:pos + 13])
        if kind == 0x02 and length - 9 > 200:   # media: the large packets it sends
            times.append(sec + usec / 1e6)
        pos += 4 + length
    return [b - times[0] for a, b in zip(times, times[1:]) if b - a > OUTAGE_S]


def clicks(rt, path):
    """(clicks, clicks at underruns, largest curvature away from them,
    seconds checked) over the part of the WAV that sounds, its first and last
    0.3 s left out. An underrun (a silence run in the output) is a
    discontinuity whatever the playout does: clicks within OUTAGE_MARGIN_S of
    one are counted apart."""
    rate, channels = rt.read_wav(path)
    x = channels[0]
    sounding = [i for i, v in enumerate(x) if abs(v) > 0.01]
    if not sounding:
        return 0, 0, 0.0, 0.0
    first, last = sounding[0] + int(0.3 * rate), sounding[-1] - int(0.3 * rate)
    silences, i = [], first
    while i < last:
        if x[i] == 0 and x[i + 1] == 0:
            j = i
            while j < last and x[j] == 0:
                j += 1
            if j - i > rate // 1000:
                silences.append((i, j))
            i = j
        else:
            i += 1
    margin = int(OUTAGE_MARGIN_S * rate)
    count, excused, worst = 0, 0, 0.0
    for xs in channels:
        for i in range(first + 1, last - 1):
            c = abs(xs[i + 1] - 2 * xs[i] + xs[i - 1])
            near = any(a - margin <= i <= b + margin for a, b in silences)
            if not near:
                worst = max(worst, c)
            if c > CLICK:
                if near:
                    excused += 1
                else:
                    count += 1
    return count, excused, worst, max(0, last - first) / rate


def run_clock(rt, args, case, out, port):
    """SBC from a phone whose clock is CLOCK_CASES[case] ppm off: every
    packet decoded, the correction settled near that offset, the tone there
    the whole time and no click in what the output played"""
    ppm = CLOCK_CASES[case]
    long_args = copy.copy(args)
    long_args.duration = CLOCK_SECONDS
    replay, failures = replay_for(rt, long_args, case, 'sbc', port)
    if failures:
        return failures, ''
    seconds, packets = replay_seconds(replay)
    wav = os.path.join(out, 'sink-out.wav')
    port = rt.free_port(port)
    extra = ['--phone', replay, '--phone-delay', '0', '--phone-clock-ppm', str(ppm),
             '--phone-capture', os.path.join(out, 'phone.pklg')]
    sink = rt.start_sink(port, os.path.join(out, 'sink.pklg'), os.path.join(out, 'sink.log'), extra=extra)
    try:
        env = dict(os.environ, BLUECASTER_CONFIG_DIR=os.path.join(out, 'config'), BLUECASTER_SINK_PACED_WAV='1')
        cmd = ['--cli', '--hci-tcp', f'127.0.0.1:{port}', '--a2dp-sink', '--sink-output', wav,
               '--duration', str(int(seconds + 2))]
        with open(os.path.join(out, 'bluecaster.log'), 'w', encoding='utf-8', errors='replace') as log:
            try:
                rc = subprocess.run([args.bluecaster] + cmd, stdout=log, stderr=subprocess.STDOUT, env=env,
                                    timeout=seconds + 90).returncode
            except subprocess.TimeoutExpired:
                rc = 'timeout'
    finally:
        time.sleep(0.5)
        sink.terminate()
        sink.wait(10)
    failures = [] if rc == 0 else [f'BlueCaster exited with {rc}']
    log_text = rt.read_text(os.path.join(out, 'bluecaster.log'))
    sink_log = rt.read_text(os.path.join(out, 'sink.log'))
    if 'phone: done' not in sink_log:
        failures.append('the phone did not finish')
    m = TOTALS.search(log_text)
    if not m or int(m.group(2)) != packets or int(m.group(3)) or int(m.group(4)):
        failures.append(f'totals: {m.group(0) if m else "none"} (the phone sent {packets})')
    drifts = [int(x) for x in STATS.findall(log_text)]
    # The last 30 s of readings while the stream ran (the last two lines
    # may come after the phone stopped sending)
    settled = drifts[-32:-2]
    mean = sum(settled) / len(settled) if settled else 0.0
    spread = (max(settled) - min(settled)) if settled else 0
    if not settled or not (0.5 * abs(ppm) <= mean * (1 if ppm > 0 else -1) <= 1.5 * abs(ppm)):
        failures.append(f'the correction did not settle near {ppm:+.0f} ppm: mean {mean:+.0f} over {settled}')
    if not os.path.exists(wav):
        return failures + ['no WAV written'], ''
    outages = phone_outages(os.path.join(out, 'phone.pklg'))
    count, excused, worst, checked = clicks(rt, wav)
    # Underruns only where the phone paused (and the one at its end)
    late = int(m.group(5)) if m else 0
    if late > len(outages) + 1:
        failures.append(f'{late} underruns, the phone paused {len(outages)} time(s)')
    if count:
        failures.append(f'{count} click(s) away from underruns, the largest curvature {worst:.3f} '
                        f'(above {CLICK})')
    # The tone itself: its pitch moves with the correction by design, so its
    # presence is checked in the middle only, with the frequency it has there
    rate, channels = rt.read_wav(wav)
    mid = len(channels[0]) // 2
    expected = tuple(((f * (1 + mean * 1e-6), a),) for f, a in rt.TONES)
    tone_notes = []
    for xs, exp in zip(channels, expected):
        ok, block = rt.tone_block(xs[mid:mid + rate // 10], rate, exp)
        tone_notes += block
        if not ok:
            failures.append(f'no tone in the middle: {block[0]}')
    detail = (f'{m.group(2) if m else "?"} packets, drift over the last 30 s: mean {mean:+.0f} ppm, '
              f'range {spread} ppm, {count} clicks over {checked:.1f} s, {late} underrun(s) after {len(outages)} '
              f'pause(s) of the phone ({excused} clicks at them), largest curvature elsewhere {worst:.3f} | '
              f'{", ".join(tone_notes)}')
    return failures, detail
