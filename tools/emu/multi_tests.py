"""run_test.py --multi: more headphones (developer mode) end to end.

BlueCaster streams the test tone to the virtual headset (emu_sink.py) and,
beside it, to a second one on its own virtual controller (emu_headset2.py,
emu_sink.py --second-sink; bluecaster-core --cli --also). Each headset's
capture is decoded on its own (bluecaster_decode --received): its codec, no
problem found, the tone over the whole stream.

Auto gives the second headset a modest codec (the stream's where it is one,
else AAC, aptX Adaptive, aptX or SBC at bitpool 35), never SBC XQ, aptX HD
or LDAC; --also-codec chooses one.

Cases:
  same          SBC XQ on both, chosen for the second (the same endpoint
                kind on both connections)
  codecs        SBC XQ on the first, AAC by Auto on the second
  rates         SBC at 44.1 kHz on the first, Opus (48 kHz only) chosen for
                the second: the second one's audio is resampled
  auto-modest   AAC on the first; the second lists aptX HD and AAC: Auto
                takes the stream's AAC, at 192 kbps
  auto-no-hd    SBC XQ on the first; the second lists LDAC, aptX HD and
                aptX: Auto takes aptX
  manual        aptX HD chosen for the second, which lists it: used as chosen
  switch        the second starts on Auto (AAC) and switches to aptX HD 3 s
                after joining: it connects again with it, the first plays on
  join-leave    the second joins 2 s into the stream and is removed 4 s
                later; the first plays on without a gap (SBC XQ on the
                first, SBC by Auto on the second)
  align         the first reports 150 ms, the second 50 ms: the second gets
                the audio 100 ms later (its stream starts with 100 ms of
                silence, sent in real time)
  align-first   the first reports 50 ms, the second 150 ms: the first gets
                the audio 100 ms later (one pause of 100 ms in its stream)
  sink-tool     as same, with the A2DP sink tool on and a phone streaming
                AAC to it at the same time
  relay         a phone streams SBC to the A2DP sink tool, and the stream
                sends what it receives (-m bluetooth) to both headsets: the
                added headphones' capture tap with Received over Bluetooth
  own           as sink-tool without the phone, with the stream's own
                headset added too: refused, it plays its one stream and the
                second one plays (SBC by Auto)
"""

import copy
import os
import re
import shutil
import subprocess
import time

import emu_phone
import sink_tests

HEADSET2 = '00:A2:D0:00:00:05'
CASES = {
    # case: (core args, first headset's args, second headset's args, first config, second config)
    'same': (['-c', 'sbcxq', '--also-codec', 'sbcxq'], [], ['--second-codecs', 'sbc'], 'sbcxq', 'sbcxq'),
    'codecs': (['-c', 'sbcxq'], [], ['--second-codecs', 'aac'], 'sbcxq', 'aac'),
    'rates': (['-c', 'sbc', '--rate', '44100', '--also-codec', 'opus'], [], ['--second-codecs', 'opus'], 'sbc-44k',
              'opus'),
    'auto-modest': (['-c', 'aac'], [], ['--second-codecs', 'aptxhd', 'aac'], 'aac', 'aac'),
    'auto-no-hd': (['-c', 'sbcxq'], [], ['--second-codecs', 'ldac', 'aptxhd', 'aptx'], 'sbcxq', 'aptx'),
    'manual': (['-c', 'sbcxq', '--also-codec', 'aptxhd'], [], ['--second-codecs', 'aptxhd', 'aac'], 'sbcxq',
               'aptxhd'),
    'switch': (['-c', 'sbcxq', '--also-codec', 'aptxhd', '--also-codec-at', '3'], [],
               ['--second-codecs', 'aptxhd', 'aac'], 'sbcxq', 'aptxhd'),
    'join-leave': (['-c', 'sbcxq', '--also-at', '2', '--also-for', '4'], [], ['--second-codecs', 'sbc'], 'sbcxq',
                   'sbc'),
    'align': (['-c', 'sbcxq'], ['--delay-report', '150'], ['--second-codecs', 'sbc', '--second-delay-report', '50'],
              'sbcxq', 'sbc'),
    'align-first': (['-c', 'sbcxq'], ['--delay-report', '50'],
                    ['--second-codecs', 'sbc', '--second-delay-report', '150'], 'sbcxq', 'sbc'),
    'sink-tool': (['-c', 'sbcxq'], [], ['--second-codecs', 'sbc'], 'sbcxq', 'sbc'),
    'relay': (['-c', 'sbcxq'], [], ['--second-codecs', 'sbc'], 'sbcxq', 'sbc'),
    'own': (['-c', 'sbcxq'], [], ['--second-codecs', 'sbc'], 'sbcxq', 'sbc'),
}
# What bluecaster.log says of the second headset's codec (Auto's pick, its budget)
CODEC_LOG = {
    'same': 'more headphones: SBC XQ (chosen)',
    'codecs': 'more headphones: AAC (Auto, Modest budget)',
    'rates': 'more headphones: Opus (chosen)',
    'auto-modest': 'more headphones: AAC (Auto, Modest budget)',
    'auto-no-hd': 'more headphones: aptX (Auto, Modest budget)',
    'manual': 'more headphones: aptX HD (chosen)',
    'join-leave': 'more headphones: SBC (Auto, Modest budget)',
    'own': 'more headphones: SBC (Auto, Modest budget)',
}
# The second headset's Auto stream before the switch
SWITCH_FROM = 'aac'
SWITCH_AT_S = 3
# The phone's start in the relay case: once both headsets play
RELAY_DELAY_S = 4.0
CONFIGS = {
    'sbc': r'SBC 48000 Hz, joint stereo, 16 blocks, 8 subbands, loudness, bitpool 2-53$',
    'sbc-44k': r'SBC 44100 Hz, joint stereo, 16 blocks, 8 subbands, loudness, bitpool 2-53$',
    # SBC XQ: dual channel, bitpool up to 43 at 48 kHz (Auto takes it where the sink lists dual channel)
    'sbcxq': r'SBC 48000 Hz, dual channel, 16 blocks, 8 subbands, loudness, bitpool 2-43$',
    'aac': r'AAC .*48000 Hz',
    'opus': r'Opus .*48000 Hz',
    'aptx': r'aptX \d',
    'aptxhd': r'aptX HD \d',
}
DURATION = 8
# How far the measured alignment may be from the 100 ms asked for (packets
# of 10-20 ms, the virtual link's timing on a loaded machine)
ALIGN_TOLERANCE_S = 0.04
SILENT = 0.05


def decode(rt, args, capture, out, name):
    text = subprocess.run([args.decoder, capture, '-o', os.path.join(out, name), '--received'],
                          capture_output=True, text=True, encoding='utf-8', errors='replace').stdout
    with open(os.path.join(out, f'{name}_report.txt'), 'w', encoding='utf-8') as f:
        f.write(text)
    return rt.parse_report(text)


def check_headset(rt, args, out, capture, name, expected, min_audio_s, relayed_s=None):
    """One headset's received stream: its configuration, no problem, the
    tone over all of it (`relayed_s`: over the phone's stream, as long as
    that, which the relay sends after silence)"""
    failures = []
    if not os.path.exists(capture):
        return [f'{name}: no capture'], '', None
    r = decode(rt, args, capture, out, name)
    if r['streams'] != 1:
        failures.append(f'{name}: {r["streams"]} streams (expected 1)')
    if not re.match(CONFIGS[expected], r['config'] or ''):
        failures.append(f'{name}: configuration "{r["config"]}"')
    if not r['result_ok']:
        failures.extend(f'{name}: {p}' for p in r['problems'] or ['bluecaster_decode reported problems'])
    if (r['audio_s'] or 0) < min_audio_s:
        failures.append(f'{name}: only {r["audio_s"]} s of audio (at least {min_audio_s} expected)')
    detail = f'{name}: {r["config"]}, {r["packets"]} packets, {r["audio_s"]} s'
    if not r['wav']:
        return failures + [f'{name}: no decoded WAV'], detail, r
    if relayed_s is not None:
        more, notes = sink_tests.tone_while_sent(rt, r['wav'], relayed_s)
        detail += f' | {notes}'
        failures += [f'{name}: {f}' for f in more]
        return failures, detail, r
    ok, notes = rt.tone_check_stream(r['wav'], tuple((t,) for t in rt.TONES), max_end_gap=sink_tests.MAX_END_GAP_S)
    detail += f' | {notes}'
    if not ok:
        failures.append(f'{name}: tone: {notes}')
    return failures, detail, r


def onset_s(wav, rt):
    """Seconds of silence before the tone starts"""
    rate, channels = rt.read_wav(wav)
    for i, x in enumerate(channels[0]):
        if abs(x) > SILENT:
            return i / rate
    return None


def longest_pause_s(wav, rt):
    """The longest silence between the tone's start and its end (s)"""
    rate, channels = rt.read_wav(wav)
    xs = channels[0]
    loud = [i for i, x in enumerate(xs) if abs(x) > SILENT]
    if not loud:
        return 0.0
    longest, run = 0, 0
    for x in xs[loud[0]:loud[-1]]:
        run = run + 1 if abs(x) <= SILENT else 0
        longest = max(longest, run)
    return longest / rate


def sbc_arrival_of(capture, sample):
    """When (s after its first media packet) the SBC packet holding `sample`
    arrived at a headset: frames of 16 blocks x 8 subbands"""
    replay = emu_phone.extract_replay(capture)
    total = 0
    for t, data in replay['packets']:
        payload = bytes.fromhex(data)
        total += (payload[12] & 0x0F) * 128
        if total > sample:
            return t
    return None


def check_switch(rt, args, out, capture, log_text, expected):
    """The second headset of the switch case: Auto's stream, then one of
    the codec chosen after it connected again"""
    failures = []
    if not os.path.exists(capture):
        return ['second: no capture'], '', None
    r = decode(rt, args, capture, out, 'second')
    text = rt.read_text(os.path.join(out, 'second_report.txt'))
    configs = re.findall(r'Configuration : (.*)$', text, re.M)
    if len(configs) != 2 or not re.match(CONFIGS[SWITCH_FROM], configs[0]) or not re.match(CONFIGS[expected],
                                                                                            configs[1]):
        failures.append(f'second: configurations {configs} (expected {SWITCH_FROM}, then {expected})')
    if not r['result_ok']:
        failures.extend(f'second: {p}' for p in r['problems'] or ['bluecaster_decode reported problems'])
    for line in ('more headphones: AAC (Auto, Modest budget)', 'output 1: another codec chosen',
                 'output 1 connecting again for its codec', 'more headphones: aptX HD (chosen)'):
        if line not in log_text:
            failures.append(f'no "{line}" in bluecaster.log')
    return failures, f'second: {configs}, {r["packets"]} packets', r


def run_multi_case(rt, args, case, port):
    out = os.path.join(args.out, 'multi-' + case)
    shutil.rmtree(out, ignore_errors=True)
    os.makedirs(out)
    core_args, first_args, second_args, first_cfg, second_cfg = CASES[case]
    capture1, capture2 = os.path.join(out, 'sink.pklg'), os.path.join(out, 'sink2.pklg')
    extra = ['--second-sink', '--second-capture', capture2] + first_args + second_args
    tool_wav, tool_packets, relayed_s = None, None, None
    duration = DURATION
    if case in ('sink-tool', 'relay'):
        # A phone streams to the A2DP sink tool once both headsets play
        replay_args = copy.copy(args)
        replay_args.out = os.path.join(args.out, 'multi-src')
        codec_case = 'aac' if case == 'sink-tool' else 'sbc'
        replay, failures = sink_tests.replay_for(rt, replay_args, 'multi-' + case, codec_case, port)
        if failures:
            return failures, ''
        seconds, tool_packets = sink_tests.replay_seconds(replay)
        tool_wav = os.path.join(out, 'sink-out.wav')
        delay = 3 if case == 'sink-tool' else RELAY_DELAY_S
        extra += ['--phone', replay, '--phone-delay', str(delay), '--phone-capture', os.path.join(out, 'phone.pklg')]
        core_args = core_args + ['--a2dp-sink', '--sink-output', tool_wav]
        duration = DURATION + 4
        if case == 'relay':
            # The stream sends what the tool receives
            core_args += ['-m', 'bluetooth']
            relayed_s = seconds
            duration = int(RELAY_DELAY_S + seconds + 3)
    if case == 'own':
        # The stream's own headset added as well (outputs.add refuses it)
        core_args = core_args + ['--also', rt.SINK_ADDRESS]
    port = rt.free_port(port)
    sink = rt.start_sink(port, capture1, os.path.join(out, 'sink.log'), extra=extra)
    try:
        env = dict(os.environ, BLUECASTER_CONFIG_DIR=os.path.join(out, 'config'))
        cmd = ['--cli', '--hci-tcp', f'127.0.0.1:{port}', '-d', rt.SINK_ADDRESS, '--also', HEADSET2,
               '--test-tone', '--duration', str(duration), '--hci-capture-keep', 'audio',
               '--hci-capture', os.path.join(out, 'bluecaster.pklg')] + core_args
        with open(os.path.join(out, 'bluecaster.log'), 'w', encoding='utf-8', errors='replace') as log:
            try:
                rc = subprocess.run([args.bluecaster] + cmd, stdout=log, stderr=subprocess.STDOUT, env=env,
                                    timeout=duration + 90).returncode
            except subprocess.TimeoutExpired:
                rc = 'timeout'
    finally:
        time.sleep(0.5)
        sink.terminate()
        sink.wait(10)
    failures = [] if rc == 0 else [f'BlueCaster exited with {rc} (see bluecaster.log)']
    log_text = rt.read_text(os.path.join(out, 'bluecaster.log'))
    sink_log = rt.read_text(os.path.join(out, 'sink.log'))
    if 'More headphones: 00:A2:D0:00:00:05 playing' not in log_text:
        failures.append('the second headset never played')
    f1, d1, r1 = check_headset(rt, args, out, capture1, 'first', first_cfg, 0.9 * duration, relayed_s)
    joined = 4 if case == 'join-leave' else duration - 1.5
    if case == 'switch':
        f2, d2, r2 = check_switch(rt, args, out, capture2, log_text, second_cfg)
    else:
        f2, d2, r2 = check_headset(rt, args, out, capture2, 'second', second_cfg, 0.85 * joined, relayed_s)
    failures += f1 + f2
    detail = f'{d1} || {d2}'
    if case in CODEC_LOG and CODEC_LOG[case] not in log_text:
        failures.append(f'no "{CODEC_LOG[case]}" in bluecaster.log')
    for never in ('more headphones: aptX HD (Auto', 'more headphones: LDAC (Auto', 'more headphones: SBC XQ (Auto'):
        if never in log_text:
            failures.append(f'Auto took a high-rate codec: "{never}"')
    if case == 'auto-modest' and 'AAC: bit rate limited to 192000 bps' not in log_text:
        failures.append("the second headset's AAC was not limited to 192 kbps")
    if case == 'join-leave':
        if 'More headphones: 00:A2:D0:00:00:05 removed' not in log_text:
            failures.append('the second headset was not removed')
        if 'headset2: link down' not in sink_log:
            failures.append("the second headset's link did not go down after the removal")
        if r2 and (r2['audio_s'] or 0) > 5.5:
            failures.append(f'second: {r2["audio_s"]} s of audio after a removal 4 s after joining')
    if case == 'align':
        if 'more headphones: output 1 gets the audio 100 ms later' not in log_text:
            failures.append('no "output 1 gets the audio 100 ms later" in bluecaster.log')
        if 'the stream\'s headphones get the audio' in log_text:
            failures.append("the stream's own headphones were delayed")
        if r2 and r2['wav']:
            onset = onset_s(r2['wav'], rt)
            rate = 48000
            arrival = sbc_arrival_of(capture2, int((onset or 0) * rate))
            detail += f' | second: tone after {onset:.3f} s of silence, arriving {arrival:.3f} s into its stream'
            if onset is None or abs(onset - 0.1) > ALIGN_TOLERANCE_S:
                failures.append(f'second: the tone starts after {onset} s of silence, not 0.1 s')
            if arrival is None or abs(arrival - 0.1) > ALIGN_TOLERANCE_S:
                failures.append(f'second: the tone arrived {arrival} s into the stream, not 0.1 s (silence in a burst?)')
    if case == 'align-first':
        if 'the stream\'s headphones get the audio 100 ms later' not in log_text:
            failures.append('no "the stream\'s headphones get the audio 100 ms later" in bluecaster.log')
        wav1 = r1 and r1['wav']
        if wav1 and os.path.exists(wav1):
            pause = longest_pause_s(wav1, rt)
            detail += f' | first: longest pause {pause:.3f} s'
            if abs(pause - 0.1) > ALIGN_TOLERANCE_S:
                failures.append(f'first: longest pause {pause:.3f} s, expected one of 0.1 s')
    if case == 'own':
        refused = f"More headphones: {rt.SINK_ADDRESS} not added (the stream's own headphones)"
        if refused not in log_text:
            failures.append(f'no "{refused}" in bluecaster.log')
        if f'More headphones: {rt.SINK_ADDRESS} added' in log_text:
            failures.append("the stream's own headset was added")
    if case == 'relay':
        more, tool_detail = sink_tests.relay_checks(rt, log_text, sink_log, 'SBC, ', tool_packets)
        if tool_wav and os.path.exists(tool_wav) and os.path.getsize(tool_wav) > 1000:
            more.append('the tool wrote its output WAV while relaying')
        failures += [f'phone: {f}' for f in more]
        detail += f' || phone: {tool_detail}'
    if case == 'sink-tool':
        more, tool_detail = sink_tests.check_sink(rt, out, log_text, sink_log, 'AAC, ', tool_packets, tool_wav)
        failures += [f'phone: {f}' for f in more]
        detail += f' || phone: {tool_detail}'
    return failures, detail


def main(rt, args):
    wanted = args.multi or list(CASES)
    unknown = [c for c in wanted if c not in CASES]
    if unknown:
        raise SystemExit(f'Unknown multi case(s) {unknown}; known: {list(CASES)}')

    def one(index, case):
        print(f'--- multi {case} ...', flush=True)
        failures, detail = run_multi_case(rt, args, case, args.base_port + 700 + 3 * index)
        rt.print_result(failures, detail)
        return case, failures

    rt.finish(rt.run_cases(args, wanted, one, out_dir=lambda c: os.path.join(args.out, 'multi-' + c)),
              'more headphones cases', args)
