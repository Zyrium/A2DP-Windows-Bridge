"""A second simulated headset for the multi-headphone emulator cases
(run_test.py --multi): an A2DP sink on its own virtual controller on the
same link as the first one (emu_sink.py), with its own address, codecs,
delay report and HCI capture.

Used by emu_sink.py (--second-sink). Its lines start with 'headset2:'.
"""

import asyncio

from bumble.avdtp import (
    AVDTP_DELAY_REPORTING_SERVICE_CATEGORY,
    DelayReport_Command,
    Listener,
    ServiceCapabilities,
)
from bumble.device import Device
from bumble.host import Host
from bumble.transport.common import AsyncPipeSink

HEADSET2_ADDRESS = '00:A2:D0:00:00:05'


async def start_headset2(link, controller_class, codec_names, capabilities, sdp_records, codecs=None,
                         delay_report=None, capture=None, snooper_class=None):
    """The second headset on `link`: offers the codecs of `capabilities`
    (named by `codec_names`) or only `codecs`, reports `delay_report` ms once
    a stream opens. Waits to be connected, as the first one."""
    controller = controller_class('SINK2', link=link, public_address=HEADSET2_ADDRESS)
    host = Host(controller, AsyncPipeSink(controller))
    if capture and snooper_class:
        host.snooper = snooper_class(capture)
    device = Device(name='BlueCaster Test Sink 2', address=HEADSET2_ADDRESS, host=host)
    device.classic_enabled = True
    device.class_of_device = 0x240404  # Audio / Video, wearable headset
    device.sdp_service_records = {0x00010001: sdp_records(0x00010001)}
    await device.power_on()

    def on_avdtp_connection(server):
        print('headset2: AVDTP connection', flush=True)
        for name, caps in zip(codec_names, capabilities):
            if codecs and name not in codecs:
                continue
            if not codecs and name in ('aptxad', 'ssc'):
                # As the first headset: the 11th and 12th only when asked for
                continue
            sink = server.add_sink(caps)
            # Media is checked from the HCI capture (bluecaster_decode)
            sink.on_avdtp_packet = lambda packet: None
            sink.on('configuration', lambda name=name: print(f'headset2: configured {name}', flush=True))
            sink.on('start', lambda: print('headset2: started', flush=True))
            if delay_report is not None:
                sink.capabilities.append(ServiceCapabilities(AVDTP_DELAY_REPORTING_SERVICE_CATEGORY))

                async def send_delay_report(sink=sink, server=server):
                    stream = sink.stream
                    if stream is None:
                        return
                    delay = round(delay_report * 10)
                    await server.send_command(DelayReport_Command(acp_seid=stream.remote_endpoint.seid, delay=delay))
                    print(f'headset2: delay report sent ({delay / 10:.1f} ms)', flush=True)

                def report_delay(send=send_delay_report):
                    task = asyncio.ensure_future(send())
                    task.add_done_callback(lambda t: print(f'headset2: delay report failed: {t.exception()!r}',
                                                           flush=True) if t.exception() else None)
                sink.on('open', report_delay)

    listener = Listener.for_device(device)
    listener.on('connection', on_avdtp_connection)
    device.on('connection', lambda c: (print('headset2: link up', flush=True),
                                       c.on('disconnection', lambda r: print(f'headset2: link down (0x{r:02X})',
                                                                             flush=True))))
    await device.set_discoverable(True)
    await device.set_connectable(True)
    print(f'headset2: ready {HEADSET2_ADDRESS}', flush=True)
    return device
