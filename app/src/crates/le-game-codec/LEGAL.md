# Legal notes

This crate implements the vendor codec that some LE Audio gaming
dongles and headsets use in place of LC3 for their game mode (Codec ID
`FF 0A00 0200`, joint stereo, 48 kHz, 205 octets per 5 ms). BlueCaster calls
it "Game Mode (vendor codec, experimental)". It is not affiliated with,
endorsed by or supported by the codec's vendor.

## How the format was worked out

Black-box observation of a gaming dongle the author owns, for
interoperability with headsets that list this codec:

1. Known test signals (tones, sweeps, independent noise per channel,
   silence) were played into the dongle as an ordinary USB audio device.
2. The dongle streamed them to a receiver the author wrote, which posed as
   a headset that lists the codec; the receiver recorded the dongle's
   over-the-air frames (ISO SDUs) and its LE Audio control traffic.
3. The frame layout, the scale factors, the bit allocation and the
   quantisation were read from those frames. The analysis filters were
   fitted to them by least squares (they are an approximation: about
   -42 dB stopband, where the dongle's reach about -66 dB), and the
   synthesis of the decoder is the least-squares inverse of that model.

Nothing else was used:

* no firmware or software of the dongle, of headsets or of any other
  product was disassembled, decompiled or otherwise analysed;
* no source code, SDK, header, library, documentation or
  confidential material of the vendor was used, read or consulted;
* every line of code and every table in this crate was written or computed
  by the author from the observations above.

## The one-channel frames (module `mono`)

For earbuds that take one channel per ASE the dongle sends one-channel
frames (108 octets per 6.25 ms per earbud). They were worked out the same
way (a receiver posing as such earbuds, test signals, recorded frames),
with one difference: the filter bank. Filters measured from those frames
matched the 8-band cosine-modulated filter bank of the aptX Adaptive
encoder already in this repository (`app/src/crates/aptx-adaptive`,
vendored from AKS-Logic/aptx-adaptive-linux under the MIT licence; see its
LICENSE), and frames decoded with that bank's exact inverse reproduce the
test signals. The `mono` module therefore copies that crate's prototype,
butterfly and DCT constants (MIT, with that crate's notice), and its bit
allocation follows that crate's allocate() with band offsets fitted to
the dongle's frames. Nothing beyond that crate and the observations above
was used.

## What this crate is and is not

* A separate crate behind BlueCaster's `le-game-codec` Cargo feature. The
  feature is on by default, so release builds contain the encoder;
  `--no-default-features` (bluecaster-core-exe) builds without it.
* The codec is offered only while its Developer setting is on (developer
  mode; off by default), only as a device's own LE Audio preset, and only
  to headphones whose PAC records list it. Auto never picks it.
* Not a reference implementation: not bit-exact with the vendor's encoder,
  and some cases of the bit allocation are not confirmed (see the crate
  documentation and the tests).

## Rights

Interoperability is the purpose of this work (Directive 2009/24/EC,
art. 5(3) and 6, for observation of a program's behaviour). Patents of the
vendor may cover parts of the codec; none were searched. If a rights holder
objects, the crate can be removed from BlueCaster without affecting
anything else: turning the feature off (or dropping it from the default
features) builds BlueCaster without it, and nothing else depends on it.
