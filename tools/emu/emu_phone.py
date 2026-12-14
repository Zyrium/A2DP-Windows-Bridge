"""A simulated phone for the A2DP sink tool's emulator tests: an A2DP source
that connects to BlueCaster, pairs, opens a stream to one of BlueCaster's sink
endpoints and sends media.

It encodes nothing itself: it replays a stream BlueCaster's own source sent to
the virtual sink (emu_sink.py) in an earlier case, taken from that sink's HCI
capture (sink.pklg): the codec configuration of its SET_CONFIGURATION and every
media packet as it arrived, sent again with the same timing. The decoded audio
on BlueCaster's side must then be the test tone again.

Used by emu_sink.py (--phone: beside the virtual headset, on the same virtual
link) and by run_test.py --sink.
"""

import asyncio
import json
import struct

from bumble import hci
from bumble.avdtp import (
    AVDTP_AUDIO_MEDIA_TYPE,
    AVDTP_MEDIA_CODEC_SERVICE_CATEGORY,
    AVDTP_TSEP_SNK,
    MediaCodecCapabilities,
    Protocol,
)
from bumble.core import BT_BR_EDR_TRANSPORT
from bumble.device import Device
from bumble.host import Host
from bumble.transport.common import AsyncPipeSink

PHONE_ADDRESS = '00:A2:D0:00:00:03'
AVDTP_PSM = 0x0019


def extract_replay(pklg_path):
    """The first accepted SET_CONFIGURATION's media codec capability (media
    type, codec type, codec information) and the media packets that followed
    it, received by the capturing host (the sink): {'codec': hex,
    'packets': [[seconds from the first, hex], ...]}"""
    with open(pklg_path, 'rb') as f:
        data = f.read()
    pos, reasm, channels, pending_conn, pending_cfg = 0, {}, {}, {}, {}
    codec, packets, t0 = None, [], None
    while pos + 13 <= len(data):
        length, sec, usec, kind = struct.unpack('>IIIB', data[pos:pos + 13])
        payload = data[pos + 13:pos + 4 + length]
        pos += 4 + length
        if kind not in (0x02, 0x03) or len(payload) < 4:
            continue
        incoming = kind == 0x03
        handle = struct.unpack('<H', payload[0:2])[0] & 0x0FFF
        pb = (payload[1] >> 4) & 0x03
        n = struct.unpack('<H', payload[2:4])[0]
        key = (handle, incoming)
        if pb == 0x01:
            if key not in reasm:
                continue
            reasm[key] += payload[4:4 + n]
        else:
            reasm[key] = payload[4:4 + n]
        r = reasm[key]
        if len(r) < 4 or len(r) < 4 + struct.unpack('<H', r[0:2])[0]:
            continue
        l2len, cid = struct.unpack('<HH', r[0:4])
        body = r[4:4 + l2len]
        del reasm[key]
        chans = channels.setdefault(handle, [])
        if cid == 0x0001:
            off = 0
            while off + 4 <= len(body):
                code, ident, ln = body[off], body[off + 1], struct.unpack('<H', body[off + 2:off + 4])[0]
                d = body[off + 4:off + 4 + ln]
                if code == 0x02 and ln >= 4:
                    pending_conn[(handle, incoming, ident)] = struct.unpack('<HH', d[0:4])
                elif code == 0x03 and ln >= 8:
                    req = pending_conn.pop((handle, not incoming, ident), None)
                    dcid, scid, result = struct.unpack('<HHH', d[0:6])
                    if req and req[0] == AVDTP_PSM and result == 0:
                        # (cid the capturing host receives on, cid it sends to)
                        by_us = incoming  # the response came in: we asked
                        chans.append((scid if by_us else dcid, dcid if by_us else scid))
                off += 4 + ln
            continue
        for i, (local, remote) in enumerate(chans):
            if cid != (local if incoming else remote):
                continue
            if i == 0 and incoming and len(body) >= 2 and (body[0] >> 2) & 0x03 == 0 and body[0] & 0x03 == 0:
                signal = body[1] & 0x3F
                if signal == 0x03:  # SET_CONFIGURATION: ACP SEID, INT SEID, capabilities
                    off = 4
                    while off + 2 <= len(body):
                        cat, losc = body[off], body[off + 1]
                        if cat == AVDTP_MEDIA_CODEC_SERVICE_CATEGORY and codec is None:
                            pending_cfg[body[0] >> 4] = body[off + 2:off + 2 + losc]
                        off += 2 + losc
            elif i == 0 and not incoming and len(body) >= 2 and body[0] & 0x03 == 0x02 and (body[1] & 0x3F) == 0x03:
                cfg = pending_cfg.pop(body[0] >> 4, None)
                if cfg is not None and codec is None:
                    codec = cfg
            elif i == 1 and incoming and codec is not None:
                t = sec + usec / 1e6
                t0 = t if t0 is None else t0
                packets.append([round(t - t0, 6), body.hex()])
            break
    if codec is None:
        raise ValueError(f'no accepted SET_CONFIGURATION in {pklg_path}')
    return {'codec': codec.hex(), 'packets': packets}


def load_replay(path):
    with open(path, encoding='utf-8') as f:
        return json.load(f)


def vendor_ids(info):
    return struct.unpack('<IH', info[0:6]) if len(info) >= 6 else (None, None)


def pick_endpoint(endpoints, codec):
    """BlueCaster's sink endpoint for the replay's codec: the same codec type,
    for a vendor codec the same codec ID and vendor ID (aptX LL: either of its
    vendor IDs); with the configuration to send it (aptX LL: the vendor ID of
    the endpoint)"""
    codec_type, info = codec[1], codec[2:]
    for e in endpoints:
        if e.tsep != AVDTP_TSEP_SNK:
            continue
        caps = next((c for c in e.capabilities if c.service_category == AVDTP_MEDIA_CODEC_SERVICE_CATEGORY), None)
        if caps is None or caps.media_codec_type != codec_type:
            continue
        if codec_type != 0xFF:
            return e, codec
        theirs = bytes(caps.service_capabilities_bytes)[2:]
        (v1, c1), (v2, c2) = vendor_ids(info), vendor_ids(theirs)
        if c1 == c2 and (v1 == v2 or (c1 == 0x0002 and {v1, v2} <= {0x0A, 0xD7})):
            return e, codec[:2] + theirs[:4] + info[4:]
    return None, None


async def run_phone(device, target, replay, delay=0.0, volume_at=None, volume=64, hold=1.0, lead_byte=False,
                    clock_ppm=0.0, fallbacks=()):
    """Connects to `target`, pairs, streams the replay to its sink endpoint
    and closes the stream. `fallbacks`: further replays, as a phone's codec
    order: the first one whose codec `target` offers is streamed. `volume_at`: seconds into the stream when an
    absolute volume (0..127) is set over AVRCP. `lead_byte`: a 0x00 byte
    between the RTP header and the frames of every packet, as a USB aptX HD
    dongle sends it. `clock_ppm`: the phone's clock is that far off (it
    sends that much faster than real time, slower when negative). Prints
    'phone: ...' lines."""
    await asyncio.sleep(delay)
    codec = bytes.fromhex(replay['codec'])
    # As a phone: an inquiry finds BlueCaster first (only while the tool
    # makes it discoverable), with its class of device
    found = asyncio.get_running_loop().create_future()

    def on_result(address, class_of_device, _data, _rssi):
        if str(address).startswith(target) and not found.done():
            found.set_result(class_of_device)
    device.on('inquiry_result', on_result)
    await device.start_discovery()
    cod = await asyncio.wait_for(found, 60)
    await device.stop_discovery()
    print(f'phone: found BlueCaster, class of device 0x{cod:06X}', flush=True)
    connection = await device.connect(target, transport=BT_BR_EDR_TRANSPORT)
    print('phone: connected', flush=True)
    await connection.authenticate()
    await connection.encrypt()
    print('phone: paired', flush=True)
    protocol = await Protocol.connect(connection)
    endpoints = list(await protocol.discover_remote_endpoints())
    sinks = sum(1 for e in endpoints if e.tsep == AVDTP_TSEP_SNK)
    print(f'phone: {len(endpoints)} endpoints, {sinks} sink endpoints', flush=True)
    endpoint, config = pick_endpoint(endpoints, codec)
    for other in fallbacks:
        if endpoint is not None:
            break
        print(f'phone: no sink endpoint for codec {codec.hex()}, trying the next one', flush=True)
        replay = other
        codec = bytes.fromhex(replay['codec'])
        endpoint, config = pick_endpoint(endpoints, codec)
    if endpoint is None:
        print(f'phone: no sink endpoint for codec {codec.hex()}', flush=True)
        return False
    caps = MediaCodecCapabilities(AVDTP_AUDIO_MEDIA_TYPE, config[1], config[2:], service_capabilities_bytes=config)
    source = protocol.add_source(caps, None)
    stream = await protocol.create_stream(source, endpoint)
    print(f'phone: configured SEID {endpoint.seid} ({config.hex()})', flush=True)
    await stream.start()
    print('phone: streaming', flush=True)
    avrcp = None
    if volume_at is not None:
        avrcp = asyncio.ensure_future(set_volume(connection, volume_at, volume))
    loop = asyncio.get_running_loop()
    start = loop.time()
    sent = 0
    for t, hexdata in replay['packets']:
        wait = start + t / (1 + clock_ppm * 1e-6) - loop.time()
        if wait > 0:
            await asyncio.sleep(wait)
        packet = bytes.fromhex(hexdata)
        if lead_byte:
            header = 12 + 4 * (packet[0] & 0x0F)
            packet = packet[:header] + bytes(1) + packet[header:]
        stream.rtp_channel.write(packet)
        sent += 1
    print(f'phone: sent {sent} packets', flush=True)
    if avrcp:
        await avrcp
    await asyncio.sleep(hold)
    await stream.stop()
    await stream.close()
    print('phone: stream closed', flush=True)
    return True


async def set_volume(connection, at, volume):
    """AVRCP: the phone's controller sets an absolute volume on BlueCaster's
    target, as Android does for a sink with absolute volume"""
    from bumble import avc, avrcp
    await asyncio.sleep(at)
    try:
        protocol = avrcp.Protocol()
        await protocol.connect(connection)
        await asyncio.sleep(0.5)
        events = await protocol.get_supported_events()
        print(f'phone: AVRCP events of BlueCaster: {[int(e) for e in events]}', flush=True)
        await protocol.send_avrcp_command(avc.CommandFrame.CommandType.CONTROL,
                                          avrcp.SetAbsoluteVolumeCommand(volume))
        print(f'phone: volume {volume} set', flush=True)
    except Exception as e:  # AVRCP is a side check: the stream goes on
        print(f'phone: AVRCP volume failed: {e!r}', flush=True)


def make_phone(link, controller_class, capture=None, snooper_class=None):
    """A phone's controller and device on `link`"""
    controller = controller_class('PHONE', link=link, public_address=PHONE_ADDRESS)
    host = Host(controller, AsyncPipeSink(controller))
    if capture and snooper_class:
        host.snooper = snooper_class(capture)
    device = Device(name='BlueCaster Test Phone', address=PHONE_ADDRESS, host=host)
    device.classic_enabled = True
    device.class_of_device = 0x5A020C  # phone, smartphone
    return device


async def start_phone(link, controller_class, replay_path, target, delay, capture=None, snooper_class=None,
                      volume_at=None, lead_byte=False, clock_ppm=0.0, fallback_paths=()):
    """The phone on `link`, streaming to `target` after `delay` seconds (a
    task; prints 'phone: done' or 'phone: failed ...')"""
    device = make_phone(link, controller_class, capture, snooper_class)
    await device.power_on()
    replay = load_replay(replay_path)
    fallbacks = [load_replay(p) for p in fallback_paths]

    async def run():
        try:
            ok = await run_phone(device, target, replay, delay, volume_at, lead_byte=lead_byte, clock_ppm=clock_ppm,
                                 fallbacks=fallbacks)
            print('phone: done' if ok else 'phone: failed', flush=True)
        except Exception as e:
            print(f'phone: failed {e!r}', flush=True)
    return asyncio.ensure_future(run())


if __name__ == '__main__':
    import argparse
    import sys
    parser = argparse.ArgumentParser(description='Extracts a replay from a sink capture')
    parser.add_argument('capture')
    parser.add_argument('out')
    a = parser.parse_args()
    r = extract_replay(a.capture)
    with open(a.out, 'w', encoding='utf-8') as f:
        json.dump(r, f)
    print(f'{len(r["packets"])} packets, codec {r["codec"]}')
    sys.exit(0)
