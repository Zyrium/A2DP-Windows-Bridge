"""Virtual LE Audio unicast sink(s) for testing BlueCaster's experimental LE Audio.

Runs Bumble virtual controllers on one in-process link (as emu_sink.py does
for A2DP):
  - controller "BlueCaster" is served as H4 over TCP; BlueCaster connects to it with
    `bluecaster-core.exe --cli --hci-tcp 127.0.0.1:<port> --le-audio -d <sink> ...`
  - one or two sink controllers, each driven by a Bumble host acting as a BAP
    unicast server (PACS, ASCS, CAS; le_audio/bap.py) plus the profile
    modules of le_audio/ (CSIP, VCP, MCP, CCP, TMAP / GMAP)

The controllers carry HCI ISO data between each other (le_audio/
controller.py). Each sink's HCI traffic, ISO data included, is written to a
PacketLogger capture so bluecaster_decode --le-audio --received can check what
arrived.

Layouts (--layout):
  stereo   one headset, Front Left + Right, 2 sink ASEs, 1 or 2 channels per
           ASE (BlueCaster uses one 2-channel ASE: 1 CIS)
  two-ase  one headset, Front Left + Right, 2 sink ASEs of 1 channel (2 CIS)
  earbuds  two earbuds, Front Left / Front Right, 1 sink ASE each (2 CIS on
           2 LE links)
  mono     one device, no location (mono), 1 sink ASE
  auracast a broadcast sink (le_audio/broadcast_sink.py): BlueCaster broadcasts
           (--auracast), the sink scans, syncs to the periodic advertising
           and the BIG (--broadcast-code for an encrypted one) and receives
           every BIS; both controllers are le_audio/broadcast.py's
           With --follow SUFFIX ... one sink per suffix, each following
           the broadcast whose name ends with it (BlueCaster with
           --auracast-layout: e.g. --follow " Front" " Rear" for pairs)
  auracast-split
           two broadcast sinks, one following "<name> L", the other
           "<name> R" (BlueCaster with --auracast --auracast-split); the
           same as --layout auracast --follow " L" " R"

--privacy: the sinks use resolvable private addresses (a new one after each
link went down); READY then lists their current RPAs, not the public
(identity) addresses.

--phone REPLAY: a phone (emu_phone.py) streams the replay over A2DP to
BlueCaster's A2DP sink tool beside the LE Audio side (a broadcast of what it
receives); its lines start with 'phone:'. With --second-port PORT a second
BlueCaster controller (classic, for the tool on a second adapter) is served
over that port; --phone-to-second sends the phone's stream to it.

Run with the Python of the tools/emu virtual environment (see setup_env.py).
Prints "READY <host:port> sinks=<addr>[,<addr>]" once BlueCaster can connect;
stops on SIGTERM / Ctrl+C.
"""

import argparse
import asyncio
import logging
import os

import bumble.logging
from bumble.transport import open_transport

import le_audio
from le_audio import broadcast_sink
from le_audio.broadcast import BroadcastController
from le_audio.controller import LeEmuController, LeLocalLink
from le_audio.sink import SinkContext, create_device, current_address, power_on_and_advertise

BLUECASTER_ADDRESS = '00:A2:D0:00:00:11'
# Unicast layouts use the first two; a broadcast sink per --follow suffix
SINK_ADDRESSES = ['00:A2:D0:00:00:12', '00:A2:D0:00:00:13', '00:A2:D0:00:00:14', '00:A2:D0:00:00:15']
FL, FR = 0x1, 0x2

LAYOUTS = {
    # name: [(name, locations, sink ASEs, channel counts), ...]
    'stereo': [('BlueCaster LE', FL | FR, 2, [1, 2])],
    'two-ase': [('BlueCaster LE', FL | FR, 2, [1])],
    'earbuds': [('BlueCaster LE L', FL, 1, [1]), ('BlueCaster LE R', FR, 1, [1])],
    'mono': [('BlueCaster LE M', 0, 1, [1])],
    'auracast': [],   # one broadcast sink, no unicast server
    'auracast-split': [],   # two broadcast sinks, on "<name> L" and "<name> R"
}

log = logging.getLogger('emu_le_audio')


def capture_path(base, index):
    if not base or index == 0:
        return base
    root, ext = os.path.splitext(base)
    return f'{root}-{index + 1}{ext}'


async def start_phone(link, args):
    """--phone: a phone streaming to BlueCaster's A2DP sink tool"""
    import emu_phone
    from emu_sink import BLUECASTER2_ADDRESS, EmuController, PacketLoggerSnooper
    target = BLUECASTER2_ADDRESS if args.phone_to_second else BLUECASTER_ADDRESS
    await emu_phone.start_phone(link, EmuController, args.phone, target, args.phone_delay,
                                args.phone_capture, PacketLoggerSnooper)


async def start_second(link, args):
    """--second-port: a second BlueCaster controller (the A2DP sink tool's
    own adapter), BR/EDR as a real adapter"""
    from emu_sink import BLUECASTER2_ADDRESS, DUAL_MODE_FEATURES, EmuController
    transport2 = await open_transport(f'tcp-server:127.0.0.1:{args.second_port}')
    second = EmuController('BlueCaster2', host_source=transport2.source, host_sink=transport2.sink,
                           link=link, public_address=BLUECASTER2_ADDRESS)
    second.lmp_features = DUAL_MODE_FEATURES


async def main(args):
    link = LeLocalLink()
    transport = await open_transport(f'tcp-server:127.0.0.1:{args.port}')
    bluecaster = (BroadcastController if args.layout.startswith('auracast') else LeEmuController)(
        'BlueCaster',
        host_source=transport.source,
        host_sink=transport.sink,
        link=link,
        public_address=BLUECASTER_ADDRESS,
    )
    if args.digest_seq is not None:
        broadcast_sink.DIGEST_SEQ = args.digest_seq
    if args.second_port:
        await start_second(link, args)
    if args.phone:
        if not args.phone_to_second:
            # BTstack makes the PC discoverable only on a controller that
            # lists BR/EDR, as a real adapter
            from emu_sink import DUAL_MODE_FEATURES
            bluecaster.lmp_features = DUAL_MODE_FEATURES
        await start_phone(link, args)
    follow = [' L', ' R'] if args.layout == 'auracast-split' else args.follow
    if args.layout.startswith('auracast') and follow:
        if len(follow) > len(SINK_ADDRESSES):
            raise SystemExit(f'--follow takes at most {len(SINK_ADDRESSES)} suffixes')
        for index, suffix in enumerate(follow):
            await broadcast_sink.start(link, SINK_ADDRESSES[index], capture_path(args.capture, index),
                                       args.broadcast_code, suffix)
        print(f'READY 127.0.0.1:{args.port} sinks={",".join(SINK_ADDRESSES[:len(follow)])}', flush=True)
        await asyncio.get_running_loop().create_future()
    if args.layout == 'auracast':
        await broadcast_sink.start(link, SINK_ADDRESSES[0], args.capture, args.broadcast_code)
        print(f'READY 127.0.0.1:{args.port} sinks={SINK_ADDRESSES[0]}', flush=True)
        await asyncio.get_running_loop().create_future()
    sinks = []
    for index, (name, locations, ases, counts) in enumerate(LAYOUTS[args.layout]):
        sink = SinkContext(index=index, address=SINK_ADDRESSES[index], name=name, locations=locations,
                           sink_ases=ases, channel_counts=counts, privacy=args.privacy)
        create_device(link, sink, capture_path(args.capture, index))
        le_audio.configure_sink(sink, args)
        sinks.append(sink)
        snooper = sink.device.host.snooper
        if args.capture_from_link > 1 and snooper is not None:
            # A run before the checked one stays out of the capture
            snooper.paused = True
            links = {'count': 0}

            def on_link(_connection, snooper=snooper, links=links, name=name):
                links['count'] += 1
                if links['count'] == args.capture_from_link:
                    snooper.paused = False
                    log.info('%s: capture started (link %d)', name, links['count'])
            sink.device.on('connection', on_link)
    for sink in sinks:
        await power_on_and_advertise(sink)
        await le_audio.start(sink, args)
    if args.drop_link_after:
        # Link loss test: the first sink ends its LE link once, some time
        # after BlueCaster connected (BlueCaster must set the stream up again)
        def on_connection(connection):
            async def drop():
                await asyncio.sleep(args.drop_link_after)
                log.info('%s: dropping the LE link (--drop-link-after)', sinks[0].name)
                await connection.disconnect()
            if not getattr(main, 'dropped', False):
                main.dropped = True
                asyncio.get_running_loop().create_task(drop())
        sinks[0].device.on('connection', on_connection)
    print(f'READY 127.0.0.1:{args.port} sinks={",".join(current_address(s) for s in sinks)}', flush=True)
    await asyncio.get_running_loop().create_future()


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument('--port', type=int, default=9001, help='TCP port for BlueCaster (H4)')
    parser.add_argument('--capture', help='PacketLogger capture of the (first) sink; '
                                          'further sinks get -2, -3 before the extension')
    parser.add_argument('--layout', choices=sorted(LAYOUTS), default='stereo')
    parser.add_argument('--log-level', default='WARNING')
    parser.add_argument('--capture-from-link', type=int, default=1, metavar='N',
                        help="each sink's capture starts with its Nth LE link (earlier links are not recorded)")
    parser.add_argument('--drop-link-after', type=float, metavar='SECONDS',
                        help='the first sink drops its LE link once, this long after BlueCaster connected')
    parser.add_argument('--privacy', action='store_true',
                        help='sinks advertise with resolvable private addresses (IRK distributed when paired) '
                             'and take a new one whenever a link went down')
    parser.add_argument('--broadcast-code', metavar='CODE',
                        help='auracast: the Broadcast_Code the sink syncs to the BIG with (UTF-8, at most 16 bytes)')
    parser.add_argument('--follow', nargs='+', metavar='SUFFIX', default=[],
                        help='auracast: one sink per suffix, each following the broadcast whose name ends with it')
    parser.add_argument('--phone', metavar='REPLAY',
                        help='a phone streaming this replay (emu_phone.py) to the A2DP sink tool of BlueCaster')
    parser.add_argument('--phone-delay', type=float, default=1.0, metavar='S',
                        help='with --phone: seconds before the phone connects')
    parser.add_argument('--phone-capture', help='with --phone: PacketLogger capture of the phone')
    parser.add_argument('--second-port', type=int, metavar='PORT',
                        help='a second BlueCaster controller (classic) over this TCP port')
    parser.add_argument('--phone-to-second', action='store_true',
                        help='with --phone and --second-port: the phone streams to the second controller')
    parser.add_argument('--digest-seq', type=int, metavar='SEQ',
                        help='auracast: the sequence number of the SDU whose digest each BIS logs (default 300)')
    le_audio.add_arguments(parser)
    bumble.logging.setup_basic_logging(parser.parse_known_args()[0].log_level)
    logging.getLogger('emu_le_audio').setLevel(logging.INFO)
    asyncio.run(main(parser.parse_args()))
