"""Game Mode (vendor codec, experimental): the cases game-mode and
game-mode-tws. They need
bluecaster-core.exe with the le-game-codec feature and bluecaster_decode with
BLUECASTER_LE_GAME_CODEC (both on by default).

The sink lists Game Mode's vendor codec (emu --game-codec) next to LC3;
BlueCaster streams it with --le-game-mode: one CIS, 205-octet joint-stereo
frames per 5 ms, the Game context (game-mode-tws: two sinks of one channel
each, so a CIS per earbud with 108-octet one-channel frames per 6.25 ms).
Besides the usual checks (the test tone in
every 100 ms block, sent = received), check() measures the encoder's SNR
through the decoder (le_game_codec.h, the crate's decoder ported): the
decoded tone against a fitted sine of the same frequency, per channel, over
the middle second of the stream. The fitted analysis filters keep it
around 30-45 dB for these tones; under MIN_SNR_DB fails.
"""

import math
import struct
import wave

from .case import Case

MIN_SNR_DB = 25.0
TONES = (1000.0, 1500.0)   # --test-tone: left, right

CASES = [
    Case('game-mode', 'stereo', r'Game Mode 48000 Hz 5 ms 205 octets, 2 channel\(s\) over 1 CIS',
         sink_args=['--game-codec'], bluecaster_args=['--le-game-mode'], tags=('game-mode',)),
    # Earbuds of one channel each: the one-channel form, a CIS per earbud
    Case('game-mode-tws', 'earbuds', r'Game Mode 48000 Hz 6.25 ms 108 octets, 2 channel\(s\) over 2 CIS',
         sink_args=['--game-codec'], bluecaster_args=['--le-game-mode'], tags=('game-mode',)),
]


def read_stereo(path):
    with wave.open(path, 'rb') as w:
        rate, frames = w.getframerate(), w.readframes(w.getnframes())
    pcm = struct.unpack(f'<{len(frames) // 2}h', frames)
    return rate, [x / 32768.0 for x in pcm[0::2]], [x / 32768.0 for x in pcm[1::2]]


def snr_db(xs, freq, rate):
    """SNR (dB) of a tone: the least-squares sine of `freq` (any phase and
    amplitude) against what is left"""
    w = 2 * math.pi * freq / rate
    c = [math.cos(w * i) for i in range(len(xs))]
    s = [math.sin(w * i) for i in range(len(xs))]
    cc, ss, cs = sum(v * v for v in c), sum(v * v for v in s), sum(a * b for a, b in zip(c, s))
    xc, xs_ = sum(a * b for a, b in zip(xs, c)), sum(a * b for a, b in zip(xs, s))
    det = cc * ss - cs * cs
    a, b = (xc * ss - xs_ * cs) / det, (xs_ * cc - xc * cs) / det
    signal = residual = 0.0
    for x, cv, sv in zip(xs, c, s):
        fit = a * cv + b * sv
        signal += fit * fit
        residual += (x - fit) ** 2
    return 10 * math.log10(signal / residual) if residual else 99.0


def check(case, ctx):
    if 'game-mode' not in case.tags:
        return []
    failures = []
    for path in ctx['received'].get('wavs', []):
        rate, left, right = read_stereo(path)
        mid = len(left) // 2
        part = slice(max(0, mid - rate // 2), mid + rate // 2)
        snrs = [snr_db(ch[part], freq, rate) for ch, freq in zip((left, right), TONES)]
        print(f'    Game Mode SNR: left {snrs[0]:.1f} dB, right {snrs[1]:.1f} dB (at least {MIN_SNR_DB} dB)')
        for name, value in zip(('left', 'right'), snrs):
            if value < MIN_SNR_DB:
                failures.append(f'Game Mode SNR {name} {value:.1f} dB < {MIN_SNR_DB} dB')
    return failures
