import trio


async def main():
    trio.sleep(1)
    trio.lowlevel.checkpoint()
    trio.open_tcp_stream("host", 80)
