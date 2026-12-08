"""LE Audio probe: a real USB adapter poses as an LE Audio headset and logs
what a source (a phone, a USB dongle) configures on it.

Research tool for vendor codecs (aptX Lite / aptX Adaptive over LE Audio):
the probe publishes the PACS records of a real headset (PROFILES, copied
from BlueCaster's own logs of that headset, including the Qualcomm
vendor-codec records) and accepts whatever the source asks for. Every
write to the ASE Control Point is logged raw and decoded (codec ID,
Codec_Specific_Configuration as LTVs, QoS, metadata), every CIS with its
parameters, and the SDUs that arrive on each CIS (count, sizes, the first
--save-sdus of them written to a file) so the codec framing can be studied.

Bumble host on a real controller (open_transport('usb:VID:PID')): the
adapter needs the WinUSB driver (as for BlueCaster) and must not be in use
by BlueCaster at the same time. Realtek firmware: --rtk-firmware-dir (for
example BlueCaster's %APPDATA%\\BlueCaster\\firmware), passed to Bumble as
BUMBLE_RTK_FIRMWARE_DIR.

    .venv\\Scripts\\python lea_probe.py --transport usb:0B05:1D70 \\
        --rtk-firmware-dir %APPDATA%\\BlueCaster\\firmware --out out\\probe

Output in --out: probe.log (the decoded log), hci.pklg (PacketLogger
capture, ISO data included), --keys (bonding, shared by every
--out so the source can reconnect; next to it <keys>_gatt.json, the GATT
layout each source saw: another --profile or --no-mic sends it Service
Changed), sdus-<hhmmss>-<cis handle>-<direction>.bin (length-prefixed SDUs:
u16 length, u32 timestamp, payload).

--play DEVICE decodes LC3 streams (liblc3, --lc3-dll) and plays them on an
output device (--list-audio); vendor codecs are only recorded. --play and
--list-audio need sounddevice, which requirements.txt leaves out:

    .venv\\Scripts\\pip install sounddevice

Build lc3.dll from the repository root in a VS developer prompt:

    mkdir tools\\emu\\out\\lc3
    cl /LD /O2 /Iextern\\btstack\\3rd-party\\lc3-google\\include ^
       extern\\btstack\\3rd-party\\lc3-google\\src\\*.c ^
       /Fo:tools\\emu\\out\\lc3\\ /Fe:tools\\emu\\out\\lc3\\lc3.dll

The ASEs report the probe's preferred QoS (--preferred-*), not the
headset's. A source may choose its QoS from these values.

The microphone (source PAC and ASE, --no-mic drops them) sends nothing by
default (the probe has no vendor encoder); a source that needs microphone
data may then stop the stream after a while. --mic-fill BYTE sends SDUs of
the configured size, all BYTE, on every source ASE.
"""

import argparse
import asyncio
import json
import logging
import os
import struct
import time
from array import array

import bumble.logging
from bumble import att, gatt, hci, utils
from bumble.core import AdvertisingData
from bumble.device import Device
from bumble.keys import JsonKeyStore
from bumble.pairing import PairingConfig, PairingDelegate
from bumble.profiles.ascs import (ASE_Operation, AseReasonCode, AseResponseCode, AseStateMachine, AudioRole,
                                  AudioStreamControlService)
from bumble.transport import open_transport

from le_audio.controller import PacketLoggerSnooper

log = logging.getLogger('lea_probe')
HERE = os.path.dirname(os.path.abspath(__file__))


def pac(text):
    """PAC record list as BlueCaster logs it: "[01, FF, 0A, ...]"."""
    return bytes(int(x, 16) for x in text.strip('[] ').split(','))


# Each profile: what a headset published in PACS (BlueCaster's DEBUG log,
# "Sink PAC 0x....: [...]"), its locations, contexts and ASE counts.
PROFILES = {
    # EarFun Air Pro 4+ (QCC, TWS behind one LE link): LC3, aptX Lite
    # (Qualcomm 0x000A codec 0x0002, Game) and aptX Adaptive (codec 0x0001,
    # 48 / 96 kHz, contexts 0x0D84)
    'earfun-air-pro-4': dict(
        name='LEA Probe',
        appearance=0x0941,
        sink_pacs=[
            pac('[01, 06, 00, 00, 00, 00, 13, 03, 01, B4, 00, 02, 02, 13, 02, 03, 01, 05, 04, 4B, 00, BE, 00, '
                '02, 05, 02, 14, 03, 01, 08, 00, 0F, FF, 0A, 00, 0B, 10, 01, 02, 00, 00, 00, 00, 00, 00, 00, 00]'),
            pac('[02, 06, 00, 00, 00, 00, 13, 03, 01, B4, 00, 02, 02, 23, 02, 03, 01, 05, 04, 1E, 00, 50, 00, '
                '02, 05, 02, 04, 03, 01, 42, 02, 06, 00, 00, 00, 00, 13, 03, 01, B4, 00, 02, 02, 23, 02, 03, 01, '
                '05, 04, 1E, 00, BE, 00, 02, 05, 02, 04, 03, 01, 84, 0D]'),
            pac('[01, FF, 0A, 00, FF, FF, 00, 00]'),
            pac('[02, FF, 0A, 00, 02, 00, 0D, 03, 01, 80, 00, 02, 03, 01, 05, 04, 14, 00, F4, 01, 14, 03, 01, '
                '08, 00, 0F, FF, 0A, 00, 0B, 12, 00, 00, 01, 00, 00, 00, 00, 00, 00, 00, FF, 0A, 00, 01, 00, 0D, '
                '03, 01, 80, 82, 02, 03, 01, 05, 04, 5A, 00, D0, 07, 14, 03, 01, 84, 0D, 0F, FF, 0A, 00, 0B, 11, '
                '00, 02, 28, 01, 00, 00, 00, 00, 00, 00]'),
        ],
        source_pacs=[
            pac('[01, 06, 00, 00, 00, 00, 13, 03, 01, 04, 00, 02, 02, 13, 02, 03, 01, 05, 04, 1E, 00, 28, 00, '
                '02, 05, 02, 14, 03, 01, 08, 00, 0F, FF, 0A, 00, 0B, 10, 01, 02, 00, 00, 00, 00, 00, 00, 00, 00]'),
            pac('[02, 06, 00, 00, 00, 00, 13, 03, 01, 80, 00, 02, 02, 23, 02, 03, 01, 05, 04, 4B, 00, 9B, 00, '
                '02, 05, 02, 04, 03, 01, 40, 00, 06, 00, 00, 00, 00, 13, 03, 01, 34, 00, 02, 02, 23, 02, 03, 01, '
                '05, 04, 1E, 00, 50, 00, 02, 05, 02, 04, 03, 01, 42, 02]'),
            pac('[01, FF, 0A, 00, FF, FF, 00, 00]'),
            pac('[01, FF, 0A, 00, 02, 00, 0D, 03, 01, 04, 00, 02, 03, 01, 05, 04, 14, 00, F4, 01, 14, 03, 01, '
                '08, 00, 0F, FF, 0A, 00, 0B, 12, 00, 00, 01, 00, 00, 00, 00, 00, 00, 00]'),
        ],
        sink_locations=0x3,
        source_locations=0x3,
        supported_contexts=(0x0FFF, 0x0FFF),
        available_contexts=(0x0FCF, 0x024B),
        sink_ases=4,
        source_ases=2,
        tmap_role=0x002A,   # CT + UMR + BMR
        class_of_device=0x244404,   # audio, headset / wearable (as the FMA120 reported it)
    ),
}

# Codec_Specific_Configuration LTV types (BAP) for the decoded log
CONFIG_LTV = {1: 'Sampling_Frequency', 2: 'Frame_Duration', 3: 'Audio_Channel_Allocation',
              4: 'Octets_Per_Codec_Frame', 5: 'Codec_Frame_Blocks_Per_SDU'}
METADATA_LTV = {1: 'Preferred_Audio_Contexts', 2: 'Streaming_Audio_Contexts', 3: 'Program_Info',
                4: 'Language', 5: 'CCID_List', 6: 'Parental_Rating', 7: 'Program_Info_URI',
                8: 'Extended_Metadata', 9: 'Audio_Active_State', 0xFE: 'Extended', 0xFF: 'Vendor_Specific'}


def ltvs(data, names):
    """'type=value' list of LTV structures (raw hex if they don't parse)."""
    out, i = [], 0
    while i < len(data):
        length = data[i]
        if length == 0 or i + 1 + length > len(data):
            out.append(f'<bad LTV at {i}: {data[i:].hex(" ")}>')
            break
        kind, value = data[i + 1], data[i + 2:i + 1 + length]
        out.append(f'{names.get(kind, f"0x{kind:02X}")}={value.hex(" ") or "-"}')
        i += 1 + length
    return ', '.join(out) or '(none)'


def coding_format(codec_id):
    """'LC3' or 'vendor 0x000A codec 0x0002' of a hci.CodingFormat."""
    if codec_id.codec_id == hci.CodecID.VENDOR_SPECIFIC:
        return f'vendor company 0x{codec_id.company_id:04X} codec 0x{codec_id.vendor_specific_codec_id:04X}'
    return getattr(codec_id.codec_id, 'name', f'0x{int(codec_id.codec_id):02X}')


def describe_operation(data):
    """The decoded ASE Control Point write, one line per ASE."""
    try:
        op = ASE_Operation.from_bytes(data)
    except Exception as error:   # noqa: BLE001 (log whatever came)
        return [f'(not decoded: {error})']
    name = op.op_code.name
    lines = []
    for index, ase_id in enumerate(op.ase_id):
        def field(attr):
            return getattr(op, attr)[index]
        if name == 'CONFIG_CODEC':
            config = bytes(field('codec_specific_configuration'))
            lines.append(f'ASE {ase_id}: Config Codec target latency {field("target_latency")} '
                         f'PHY {field("target_phy")} {coding_format(field("codec_id"))}; '
                         f'config ({len(config)} bytes) {config.hex(" ")} -> {ltvs(config, CONFIG_LTV)}')
        elif name == 'CONFIG_QOS':
            lines.append(f'ASE {ase_id}: Config QoS CIG {field("cig_id")} CIS {field("cis_id")} '
                         f'SDU interval {field("sdu_interval")} us framing {field("framing")} PHY {field("phy")} '
                         f'max SDU {field("max_sdu")} RTN {field("retransmission_number")} '
                         f'max latency {field("max_transport_latency")} ms '
                         f'presentation delay {field("presentation_delay")} us')
        elif name in ('ENABLE', 'UPDATE_METADATA'):
            metadata = bytes(field('metadata'))
            lines.append(f'ASE {ase_id}: {name} metadata {metadata.hex(" ") or "-"} -> {ltvs(metadata, METADATA_LTV)}')
        else:
            lines.append(f'ASE {ase_id}: {name}')
    return lines


def pacs_service(profile):
    """PACS with the profile's raw PAC records (one characteristic each)."""
    def readable(uuid, value):
        return gatt.Characteristic(uuid, gatt.Characteristic.Properties.READ | gatt.Characteristic.Properties.NOTIFY,
                                   gatt.Characteristic.Permissions.READ_REQUIRES_ENCRYPTION, value)
    chars = [readable(gatt.GATT_SINK_PAC_CHARACTERISTIC, record) for record in profile['sink_pacs']]
    chars.append(readable(gatt.GATT_SINK_AUDIO_LOCATION_CHARACTERISTIC, struct.pack('<I', profile['sink_locations'])))
    if profile['source_pacs']:
        chars += [readable(gatt.GATT_SOURCE_PAC_CHARACTERISTIC, record) for record in profile['source_pacs']]
        chars.append(readable(gatt.GATT_SOURCE_AUDIO_LOCATION_CHARACTERISTIC,
                              struct.pack('<I', profile['source_locations'])))
    chars.append(readable(gatt.GATT_AVAILABLE_AUDIO_CONTEXTS_CHARACTERISTIC,
                          struct.pack('<HH', *profile['available_contexts'])))
    chars.append(readable(gatt.GATT_SUPPORTED_AUDIO_CONTEXTS_CHARACTERISTIC,
                          struct.pack('<HH', *profile['supported_contexts'])))
    return gatt.Service(gatt.GATT_PUBLISHED_AUDIO_CAPABILITIES_SERVICE, chars)


def refuse_reads(device):
    """A read of a write-only value (the ASE Control Point) gets Read Not
    Permitted: Bumble's AttributeValue without a read function raises
    instead, no response goes out and the source waits 30 s for it, then
    disconnects."""
    def refuse(_connection):
        raise att.ATT_Error(error_code=att.ATT_READ_NOT_PERMITTED_ERROR)
    for attribute in device.gatt_server.attributes:
        value = attribute.value
        if isinstance(value, (att.AttributeValue, att.AttributeValueV2)) and value._read is None:
            value._read = refuse


def ordered_release(device, ase):
    """Release as Bumble does it, with the Idle notification last. Bumble
    notifies Idle from a task that runs before the control point handler
    sends the Releasing value it took at the write, so the source sees Idle,
    then Releasing, and waits for Idle until it drops the link (FMA120
    opening the microphone: Release of both sinks, 30 s nothing, disconnect
    0x13). A failed Remove ISO Data Path (the CIS already gone) also left
    the ASE in Releasing."""
    def on_release():
        if ase.state == AseStateMachine.State.IDLE:
            return AseResponseCode.INVALID_ASE_STATE_MACHINE_TRANSITION, AseReasonCode.NONE
        ase.state = AseStateMachine.State.RELEASING

        async def to_idle():
            await asyncio.sleep(0.05)       # after the control point's notifications
            if ase.cis_link:
                try:
                    await ase.cis_link.remove_data_path([ase.role])
                except Exception as e:  # noqa: BLE001
                    log.debug('ASE %d: remove data path: %s', ase.ase_id, e)
            ase.state = AseStateMachine.State.IDLE
            await device.notify_subscribers(ase, ase.value)
        utils.cancel_on_event(device, 'flush', to_idle())
        return AseResponseCode.SUCCESS, AseReasonCode.NONE
    return on_release


class GattLayout:
    """A bonded source keeps the handles and PAC records it read before
    (and does not read them again on its own). The layout seen by each
    source is kept next to --keys; when it differs (another --profile,
    --no-mic), the source gets Service Changed for the whole range."""
    VERSION = 'v2'      # the service order; a new value makes every known source rediscover

    def __init__(self, path, layout):
        self.path, self.layout = path, f'{self.VERSION}|{layout}'

    def load(self):
        try:
            with open(self.path, encoding='utf-8') as f:
                return json.load(f)
        except (OSError, ValueError):
            return {}

    def remember(self, address):
        peers = self.load()
        if peers.get(address) != self.layout:
            peers[address] = self.layout
            try:
                with open(self.path, 'w', encoding='utf-8') as f:
                    json.dump(peers, f, indent=1)
            except OSError as e:
                log.warning('cannot save %s: %s', self.path, e)

    async def check(self, device, connection):
        address = str(connection.peer_address)
        seen = self.load().get(address)
        self.remember(address)
        if seen is None or seen == self.layout:
            return
        await asyncio.sleep(0.5)
        log.info('GATT database changed (%s -> %s): Service Changed to %s', seen, self.layout, address)
        try:
            # forced: Bumble keeps no subscriptions across connections
            await device.gatt_server._indicate_single_bearer(
                connection, device.gatt_service.service_changed_characteristic,
                struct.pack('<HH', 0x0001, 0xFFFF), True)
        except Exception as e:  # noqa: BLE001
            log.warning('Service Changed failed: %s', e)


class SduRecorder:
    """Counts the SDUs of one CIS direction and keeps the first N in a file."""

    def __init__(self, out_dir, handle, direction, keep):
        self.name = f'CIS 0x{handle:04X} {direction}'
        # One file per CIS (the controller reuses handles): time of day in the name
        self.path = os.path.join(out_dir, f'sdus-{time.strftime("%H%M%S")}-{handle:04x}-{direction}.bin')
        self.file = open(self.path, 'wb') if keep else None
        self.keep = keep
        self.count = self.empty = self.lost = self.saved = 0
        self.sizes = {}
        self.started = time.monotonic()
        self.pending = None        # (time stamp, status, fragments) of an SDU in pieces
        self.on_sdu = None         # (data, packet status) per SDU: --play

    def __call__(self, packet):
        # PB flag: 0b10 complete SDU, 0b00 first fragment, 0b01 continuation, 0b11 last
        fragment = bytes(packet.iso_sdu_fragment)
        # Bumble's ISO-in-ACL workaround (Realtek) compares the SDU length with
        # the status bits in it, so a lost SDU (status 0b10, 0 bytes) comes
        # as a "first fragment": it is whole when the fragment holds the SDU
        if packet.pb_flag == 0b00 and packet.iso_sdu_length is not None \
                and len(fragment) >= packet.iso_sdu_length:
            self.pending = None
            self.sdu(fragment[:packet.iso_sdu_length], packet.time_stamp, packet.packet_status_flag)
            return
        if packet.pb_flag == 0b00:
            # Only the first fragment carries the packet status
            self.pending = (packet.time_stamp, packet.packet_status_flag, [fragment])
            return
        if packet.pb_flag in (0b01, 0b11):
            if self.pending is None:
                return             # the start was missed
            self.pending[2].append(fragment)
            if packet.pb_flag == 0b01:
                return
            stamp, status, pieces = self.pending
            self.pending = None
            self.sdu(b''.join(pieces), stamp, status)
            return
        self.sdu(fragment, packet.time_stamp, packet.packet_status_flag)

    def sdu(self, data, stamp, status):
        status = status or 0
        self.count += 1
        if status:
            self.lost += 1       # the controller marks it lost / bad
        elif not data:
            self.empty += 1
        self.sizes[len(data)] = self.sizes.get(len(data), 0) + 1
        if self.file and self.saved < self.keep:
            self.file.write(struct.pack('<HI', len(data), stamp or 0) + data)
            self.saved += 1
            if self.saved == self.keep:
                self.close()
        if self.count == 1:
            log.info('%s: first SDU, %d bytes, status %s: %s', self.name, len(data), status, data[:64].hex(' '))

        if self.on_sdu is not None:
            self.on_sdu(data, status)

    def close(self):
        """Closes the SDU file (after --save-sdus SDUs, or when the CIS goes down)."""
        if self.file:
            self.file.close()
            self.file = None
            log.info('%s: first %d SDUs saved to %s', self.name, self.saved, self.path)

    def summary(self):
        seconds = max(time.monotonic() - self.started, 1e-6)
        sizes = ', '.join(f'{size} B x{n}' for size, n in sorted(self.sizes.items(), key=lambda kv: -kv[1])[:6])
        return f'{self.name}: {self.count} SDUs in {seconds:.1f} s ({self.count / seconds:.1f}/s), ' \
               f'{self.empty} empty, {self.lost} lost; sizes {sizes or "-"}'


def scale(pcm, gain):
    """int16 PCM bytes times gain, clipped."""
    samples = array('h', pcm)
    for i, sample in enumerate(samples):
        samples[i] = max(-32768, min(32767, int(sample * gain)))
    return samples.tobytes()


class Lc3:
    """liblc3 through ctypes (lc3.dll built from extern/btstack/3rd-party/lc3-google)."""

    def __init__(self, path):
        import ctypes
        self.ctypes = ctypes
        self.lib = lib = ctypes.CDLL(path)
        lib.lc3_decoder_size.argtypes = [ctypes.c_int, ctypes.c_int]
        lib.lc3_decoder_size.restype = ctypes.c_uint
        lib.lc3_frame_samples.argtypes = [ctypes.c_int, ctypes.c_int]
        lib.lc3_setup_decoder.argtypes = [ctypes.c_int, ctypes.c_int, ctypes.c_int, ctypes.c_void_p]
        lib.lc3_setup_decoder.restype = ctypes.c_void_p
        lib.lc3_decode.argtypes = [ctypes.c_void_p, ctypes.c_void_p, ctypes.c_int, ctypes.c_int,
                                   ctypes.c_void_p, ctypes.c_int]

    def decoder(self, dt_us, sr_hz, out_hz):
        """decode(frame or None for PLC) -> int16 PCM bytes at out_hz."""
        ctypes, lib = self.ctypes, self.lib
        memory = ctypes.create_string_buffer(lib.lc3_decoder_size(dt_us, max(sr_hz, out_hz)))
        handle = lib.lc3_setup_decoder(dt_us, sr_hz, out_hz, memory)
        if not handle:
            raise ValueError(f'liblc3: no decoder for {dt_us} us {sr_hz} Hz')
        samples = lib.lc3_frame_samples(dt_us, out_hz)
        pcm = ctypes.create_string_buffer(samples * 2)

        def decode(frame):
            lib.lc3_decode(handle, frame, len(frame) if frame else 0, 0, pcm, 1)   # 0: S16
            return pcm.raw
        decode.memory = memory     # keep the context alive with the function
        decode.samples = samples
        return decode


class Player:
    """--play: LC3 SDUs of the sink CISes decoded and played, stereo 48 kHz.

    One FIFO per output channel (left, right); every CIS feeds the channels
    of its ASE's Audio_Channel_Allocation (front left = bit 0 -> left, front
    right = bit 1 -> right; mono or no allocation -> both). A channel plays
    once --play-buffer ms are queued; more than 4x that is cut back (the
    radio and the sound card clocks drift)."""

    RATE = 48000

    def __init__(self, device, lc3_path, gain, buffer_ms):
        import threading
        import sounddevice
        self.lc3 = Lc3(lc3_path)
        self.gain = gain
        self.lock = threading.Lock()
        self.fifo = [bytearray(), bytearray()]
        self.playing = [False, False]
        self.prefill = int(self.RATE * buffer_ms / 1000) * 2
        self.limit = self.prefill * 4
        self.underruns = 0
        # WASAPI shared mode takes only the mixer's format (e.g. 6 channels
        # for a 5.1 card) unless Windows converts: auto_convert
        api = sounddevice.query_hostapis(sounddevice.query_devices(device)['hostapi'])['name']
        extra = sounddevice.WasapiSettings(auto_convert=True) if 'WASAPI' in api else None
        self.stream = sounddevice.RawOutputStream(samplerate=self.RATE, channels=2, dtype='int16',
                                                  device=device, blocksize=self.RATE // 100,
                                                  callback=self.callback, extra_settings=extra)
        info = sounddevice.query_devices(self.stream.device)
        if 'FMA120' in info['name']:
            log.warning('play: %s is the source dongle itself: what it receives comes back (a loop)',
                        info['name'])
        log.info('play: %s (%s), gain %.2f, buffer %d ms', info['name'],
                 sounddevice.query_hostapis(info['hostapi'])['name'], gain, buffer_ms)
        self.stream.start()

    @staticmethod
    def find_device(spec):
        """Output device index: a number, or a name part (WASAPI first)."""
        import sounddevice
        if spec.isdigit():
            return int(spec)
        apis = sounddevice.query_hostapis()
        matches = [(i, d) for i, d in enumerate(sounddevice.query_devices())
                   if d['max_output_channels'] > 0 and spec.lower() in d['name'].lower()]
        matches.sort(key=lambda m: 'WASAPI' not in apis[m[1]['hostapi']]['name'])
        if not matches:
            raise SystemExit(f'--play: no output device matches "{spec}" (see --list-audio)')
        return matches[0][0]

    def callback(self, outdata, frames, _time, _status):
        need = frames * 2
        channels = []
        with self.lock:
            for index, fifo in enumerate(self.fifo):
                if not self.playing[index] and len(fifo) >= self.prefill:
                    self.playing[index] = True
                if self.playing[index] and len(fifo) >= need:
                    channels.append(array('h', bytes(fifo[:need])))
                    del fifo[:need]
                else:
                    if self.playing[index]:
                        self.underruns += 1
                        self.playing[index] = False
                    channels.append(array('h', bytes(need)))
        out = array('h', bytes(need * 2))
        out[0::2], out[1::2] = channels
        outdata[:] = out.tobytes()

    def attach(self, cis_link, ases):
        """on_sdu for the CIS of these sink ASEs, or None (not LC3)."""
        streams = []      # (decoder, octets, [channels]) in SDU order
        for ase in ases:
            config = ase.codec_specific_configuration
            if ase.codec_id.codec_id != hci.CodecID.LC3:
                log.info('play: CIS 0x%04X ASE %d is %s, no decoder (not played)', cis_link.handle, ase.ase_id,
                         coding_format(ase.codec_id))
                continue
            sr_hz = config.sampling_frequency.hz
            dt_us = 7500 if int(config.frame_duration) == 0 else 10000
            allocation = int(config.audio_channel_allocation or 0)
            bits = [bit for bit in range(32) if allocation >> bit & 1] or [None]
            for bit in bits:
                targets = [0, 1] if bit is None else [0] if bit % 2 == 0 else [1]
                streams.append((self.lc3.decoder(dt_us, sr_hz, self.RATE), config.octets_per_codec_frame, targets))
            log.info('play: CIS 0x%04X ASE %d LC3 %d Hz %.1f ms %d octets, allocation 0x%X', cis_link.handle,
                     ase.ase_id, sr_hz, dt_us / 1000, config.octets_per_codec_frame, allocation)
        if not streams:
            return None
        blocks = max(1, int(getattr(ases[0].codec_specific_configuration, 'codec_frames_per_sdu', 0) or 1))

        def on_sdu(data, status):
            pieces = []
            for block in range(blocks):
                for index, (decode, octets, targets) in enumerate(streams):
                    offset = (block * len(streams) + index) * octets
                    frame = data[offset:offset + octets] if status == 0 and data else None
                    # empty SDU: the source has nothing (silence); lost or bad: PLC
                    pcm = bytes(decode.samples * 2) if status == 0 and not data else decode(frame)
                    if self.gain != 1.0:
                        pcm = scale(pcm, self.gain)
                    pieces.append((pcm, targets))
            with self.lock:
                for pcm, targets in pieces:
                    for target in targets:
                        fifo = self.fifo[target]
                        fifo += pcm
                        if len(fifo) > self.limit:
                            del fifo[:len(fifo) - self.prefill]
        return on_sdu


async def main(args):
    profile = PROFILES[args.profile]
    player = None
    if args.play is not None:
        player = Player(Player.find_device(args.play), args.lc3_dll, args.play_volume / 100, args.play_buffer)
    if args.no_mic:
        # No microphone: no source PAC, ASE or context (the source then has
        # no microphone path to wait for)
        profile = dict(profile, source_pacs=[], source_locations=0, source_ases=0,
                       available_contexts=(profile['available_contexts'][0], 0),
                       supported_contexts=(profile['supported_contexts'][0], 0))
    os.makedirs(args.out, exist_ok=True)
    os.makedirs(os.path.dirname(os.path.abspath(args.keys)), exist_ok=True)
    handler = logging.FileHandler(os.path.join(args.out, 'probe.log'), encoding='utf-8')
    handler.setFormatter(logging.Formatter('%(asctime)s %(levelname)s %(message)s'))
    log.addHandler(handler)
    spec = args.transport
    if args.rtk_firmware_dir:
        os.environ['BUMBLE_RTK_FIRMWARE_DIR'] = args.rtk_firmware_dir
        # Bumble loads the Realtek firmware only for the VID:PIDs it knows;
        # force its rtk driver for any other adapter (e.g. ASUS 0B05:1D70)
        if spec.startswith('usb:') and not spec.startswith('usb:['):
            spec = 'usb:[driver=rtk]' + spec[4:]

    log.info('opening %s', spec)
    async with await open_transport(spec) as transport:
        device = Device.with_hci(args.name or profile['name'], hci.Address('F0:F1:F2:F3:F4:F5'),
                                 transport.source, transport.sink)
        device.host.snooper = PacketLoggerSnooper(os.path.join(args.out, 'hci.pklg'))
        device.le_enabled = True
        # The FMA120 pairs "dual mode": a device must answer a classic inquiry
        # first, then its LE advertising (same address) counts. --no-classic:
        # LE only (phones find it without)
        device.classic_enabled = not args.no_classic
        device.class_of_device = profile['class_of_device']
        device.cis_enabled = True
        device.keystore = JsonKeyStore(namespace=None, filename=args.keys)
        device.pairing_config_factory = lambda connection: PairingConfig(
            sc=True, mitm=False, bonding=True,
            delegate=PairingDelegate(io_capability=PairingDelegate.IoCapability.NO_OUTPUT_NO_INPUT))

        ascs = AudioStreamControlService(
            device,
            sink_ase_id=list(range(1, profile['sink_ases'] + 1)),
            source_ase_id=list(range(profile['sink_ases'] + 1, profile['sink_ases'] + profile['source_ases'] + 1)))
        for ase in ascs.ase_state_machines.values():
            ase.preferred_framing = args.preferred_framing
            ase.preferred_phy = 0x02
            ase.preferred_retransmission_number = args.preferred_rtn
            ase.preferred_max_transport_latency = args.preferred_latency
            ase.supported_presentation_delay_min = 10000
            ase.supported_presentation_delay_max = 40000
            ase.on('state_change', lambda ase=ase: log.info('ASE %d (%s) -> %s', ase.ase_id, ase.role.name,
                                                            ase.state.name))
            ase.on_release = ordered_release(device, ase)
        # Logged with the results: a source's QoS may follow these values
        log.info('preferred QoS (the probe\'s, not the headset\'s): framing %d, PHY 0x02, RTN %d, max latency %d ms, '
                 'presentation delay 10-40 ms', args.preferred_framing, args.preferred_rtn, args.preferred_latency)

        original_write = ascs.on_write_ase_control_point

        def on_write(connection, data):
            log.info('ASE control point write: %s', bytes(data).hex(' '))
            for line in describe_operation(bytes(data)):
                log.info('  %s', line)
            return original_write(connection, data)
        ascs.ase_control_point.value = gatt.CharacteristicValue(write=on_write)

        # Fixed-size services first, PACS and ASCS (which change with
        # --profile / --no-mic) last, so the others keep their handles
        device.add_service(gatt.Service(gatt.GATT_COMMON_AUDIO_SERVICE, []))
        device.add_service(gatt.Service(gatt.GATT_TELEPHONY_AND_MEDIA_AUDIO_SERVICE, [gatt.Characteristic(
            gatt.GATT_TMAP_ROLE_CHARACTERISTIC, gatt.Characteristic.Properties.READ,
            gatt.Characteristic.Permissions.READABLE, struct.pack('<H', profile['tmap_role']))]))
        device.add_service(pacs_service(profile))
        device.add_service(ascs)
        refuse_reads(device)
        layout = GattLayout(os.path.splitext(args.keys)[0] + '_gatt.json',
                            f"{args.profile}|{'mic' if profile['source_ases'] else 'no-mic'}")

        recorders = {}

        def on_connection(connection):
            if connection.transport != hci.PhysicalTransport.LE:
                log.info('classic connection from %s', connection.peer_address)
                connection.on('disconnection', lambda reason: log.info('classic disconnection, reason 0x%02X', reason))
                connection.on('pairing', lambda keys: log.info('classic: paired (bonded)'))
                return
            log.info('LE connection from %s, interval %s', connection.peer_address, connection.parameters)
            connection.on('disconnection', lambda reason: log.info('LE disconnection, reason 0x%02X', reason))
            connection.on('pairing', lambda keys: log.info('paired (bonded)'))

            def on_encryption_change(*_):
                if connection.is_encrypted:
                    # the identity address is known by now (after pairing too)
                    asyncio.get_running_loop().create_task(layout.check(device, connection))
            connection.on('connection_encryption_change', on_encryption_change)
            connection.on('connection_parameters_update',
                          lambda: log.info('LE parameters now %s', connection.parameters))

        def on_cis_request(cis_link):
            log.info('CIS request: CIG %d CIS %d handle 0x%04X', cis_link.cig_id, cis_link.cis_id, cis_link.handle)

        async def send_microphone(cis_link):
            """--mic-fill: SDUs of max SDU bytes (all --mic-fill) on the source
            ASE of this CIS, one per SDU interval, while the CIS is up."""
            ase = next((a for a in ascs.ase_state_machines.values() if a.role == AudioRole.SOURCE
                        and a.cig_id == cis_link.cig_id and a.cis_id == cis_link.cis_id), None)
            if ase is None:
                return
            for _ in range(100):      # the ASE sets the data path up after the CIS
                if AudioRole.SOURCE in cis_link.data_paths:
                    break
                await asyncio.sleep(0.01)
            else:
                log.info('CIS 0x%04X: no source data path, no microphone data sent', cis_link.handle)
                return
            sdu = bytes([args.mic_fill]) * ase.max_sdu
            interval = ase.sdu_interval / 1e6
            log.info('CIS 0x%04X: sending %d-byte SDUs (0x%02X) every %.2f ms on ASE %d', cis_link.handle,
                     len(sdu), args.mic_fill, interval * 1000, ase.ase_id)
            sent, deadline = 0, time.monotonic()
            while cis_link.handle in recorders:
                cis_link.write(sdu)
                sent += 1
                deadline += interval
                await asyncio.sleep(max(0.0, deadline - time.monotonic()))
            log.info('CIS 0x%04X: %d microphone SDUs sent', cis_link.handle, sent)

        def on_cis_established(cis_link):
            fields = {k: getattr(cis_link, k) for k in (
                'cig_sync_delay', 'cis_sync_delay', 'transport_latency_c_to_p', 'transport_latency_p_to_c',
                'phy_c_to_p', 'phy_p_to_c', 'nse', 'bn_c_to_p', 'bn_p_to_c', 'ft_c_to_p', 'ft_p_to_c',
                'max_pdu_c_to_p', 'max_pdu_p_to_c', 'iso_interval') if hasattr(cis_link, k)}
            log.info('CIS established: CIG %d CIS %d handle 0x%04X %s', cis_link.cig_id, cis_link.cis_id,
                     cis_link.handle, fields)
            recorder = SduRecorder(args.out, cis_link.handle, 'rx', args.save_sdus)
            recorders[cis_link.handle] = recorder
            cis_link.sink = recorder
            if player is not None:
                ases = [a for a in ascs.ase_state_machines.values() if a.role == AudioRole.SINK
                        and a.cig_id == cis_link.cig_id and a.cis_id == cis_link.cis_id]
                try:
                    recorder.on_sdu = player.attach(cis_link, ases)
                except Exception:   # noqa: BLE001 (keep the probe running)
                    log.exception('play: CIS 0x%04X not played', cis_link.handle)
            if args.mic_fill is not None:
                async def run_microphone():
                    try:
                        await send_microphone(cis_link)
                    except Exception:   # noqa: BLE001 (keep the probe running)
                        log.exception('CIS 0x%04X: microphone sender failed', cis_link.handle)
                asyncio.get_running_loop().create_task(run_microphone())

            def on_cis_down(reason):
                log.info('CIS 0x%04X disconnected, reason 0x%02X; %s', cis_link.handle, reason, recorder.summary())
                recorder.close()
                recorders.pop(cis_link.handle, None)
            cis_link.on('disconnection', on_cis_down)

        device.on('connection', on_connection)
        device.on(device.EVENT_CIS_REQUEST, on_cis_request)
        device.on(device.EVENT_CIS_ESTABLISHMENT, on_cis_established)
        device.on(device.EVENT_CIS_ESTABLISHMENT_FAILURE,
                  lambda cis_link, status: log.info('CIS 0x%04X failed: 0x%02X', cis_link.handle, status))

        await device.power_on()
        version = device.host.local_version
        log.info('controller: company 0x%04X, LMP subversion 0x%04X, public address %s',
                 getattr(version, 'company_identifier', 0), getattr(version, 'lmp_subversion', 0),
                 device.public_address)
        if args.rtk_firmware_dir and getattr(version, 'lmp_subversion', 0) == 0x8761:
            log.warning('the LMP subversion is still 0x8761 (ROM code): the Realtek firmware was not loaded')

        name = (args.name or profile['name']).encode()
        sink_ctx, source_ctx = profile['available_contexts']
        # Flags: LE General Discoverable, plus "BR/EDR not supported" when LE only
        advertising = bytes(AdvertisingData([
            (AdvertisingData.FLAGS, bytes([0x06 if args.no_classic else 0x1A])),
            (AdvertisingData.APPEARANCE, struct.pack('<H', profile['appearance'])),
            (AdvertisingData.INCOMPLETE_LIST_OF_16_BIT_SERVICE_CLASS_UUIDS, struct.pack('<HH', 0x184E, 0x1855)),
            # ASCS: general announcement, available contexts, no metadata; CAS: general announcement
            (AdvertisingData.SERVICE_DATA_16_BIT_UUID, struct.pack('<HBHHB', 0x184E, 0x00, sink_ctx, source_ctx, 0)),
            (AdvertisingData.SERVICE_DATA_16_BIT_UUID, struct.pack('<HB', 0x1853, 0x00)),
        ]))
        scan_response = bytes(AdvertisingData([(AdvertisingData.COMPLETE_LOCAL_NAME, name)]))
        await device.start_advertising(own_address_type=hci.OwnAddressType.PUBLIC, advertising_data=advertising,
                                       scan_response_data=scan_response, auto_restart=True,
                                       advertising_interval_min=args.adv_interval,
                                       advertising_interval_max=args.adv_interval)
        if not args.no_classic:
            await device.set_discoverable(True)
            await device.set_connectable(True)
        log.info('advertising as "%s" (%s), profile %s; waiting for a source (Ctrl+C stops)',
                 name.decode(), device.public_address, args.profile)

        while True:
            await asyncio.sleep(args.stats_every)
            for recorder in list(recorders.values()):
                log.info('%s', recorder.summary())
            if player is not None and recorders:
                log.info('play: buffered %s ms, %d underruns', '/'.join(
                    str(len(fifo) * 500 // Player.RATE) for fifo in player.fifo), player.underruns)


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument('--transport', help='Bumble transport, e.g. usb:0B05:1D70 (WinUSB adapter)')
    parser.add_argument('--profile', choices=sorted(PROFILES), default='earfun-air-pro-4')
    parser.add_argument('--name', help='advertised name (default: the profile\'s, "LEA Probe")')
    # Defaults under tools/emu/out (ignored by git), wherever the probe runs from:
    # the keys and the capture hold Bluetooth addresses
    parser.add_argument('--out', default=os.path.join(HERE, 'out', 'lea_probe'), help='output directory')
    parser.add_argument('--keys', default=os.path.join(HERE, 'out', 'lea_probe_keys.json'),
                        help='bonding keys (shared by every --out, so a bonded source can reconnect)')
    parser.add_argument('--rtk-firmware-dir', help='Realtek firmware directory (BUMBLE_RTK_FIRMWARE_DIR)')
    parser.add_argument('--save-sdus', type=int, default=2000, metavar='N',
                        help='keep the first N SDUs of every CIS in a file (0: none)')
    parser.add_argument('--no-mic', action='store_true',
                        help='publish no microphone (no source PAC / ASE / contexts)')
    parser.add_argument('--mic-fill', type=lambda v: int(v, 0), metavar='BYTE',
                        help='send microphone SDUs of max SDU bytes, all BYTE (e.g. 0), on every source ASE')
    parser.add_argument('--no-classic', action='store_true',
                        help='LE only: not discoverable / connectable over BR/EDR')
    parser.add_argument('--adv-interval', type=float, default=100.0, metavar='MS',
                        help='advertising interval, ms (headsets in pairing mode advertise fast)')
    parser.add_argument('--stats-every', type=float, default=5.0, metavar='SECONDS')
    parser.add_argument('--preferred-framing', type=int, default=0, help='ASE preferred framing (0 unframed)')
    parser.add_argument('--preferred-rtn', type=int, default=2, help='ASE preferred retransmission number')
    parser.add_argument('--preferred-latency', type=int, default=20, help='ASE preferred max transport latency, ms')
    parser.add_argument('--play', metavar='DEVICE',
                        help='decode LC3 streams and play them on this output device (index or name part, '
                             'WASAPI preferred; not the source itself, e.g. not the FMA120)')
    parser.add_argument('--list-audio', action='store_true', help='list the audio output devices and exit')
    parser.add_argument('--play-volume', type=float, default=50.0, metavar='PERCENT',
                        help='--play gain, percent (default 50)')
    parser.add_argument('--play-buffer', type=int, default=40, metavar='MS', help='--play jitter buffer, ms')
    parser.add_argument('--lc3-dll', default=os.path.join(HERE, 'out', 'lc3', 'lc3.dll'),
                        help='liblc3 DLL (built from extern/btstack/3rd-party/lc3-google)')
    parser.add_argument('--log-level', default='WARNING', help='Bumble log level')
    args = parser.parse_args()
    if args.list_audio:
        import sounddevice
        apis = sounddevice.query_hostapis()
        for index, info in enumerate(sounddevice.query_devices()):
            if info['max_output_channels'] > 0:
                print(f'{index:3}  {apis[info["hostapi"]]["name"]:20}  {info["name"]}')
        raise SystemExit(0)
    if not args.transport:
        parser.error('--transport is required')
    bumble.logging.setup_basic_logging(args.log_level)
    log.setLevel(logging.INFO)
    asyncio.run(main(args))
