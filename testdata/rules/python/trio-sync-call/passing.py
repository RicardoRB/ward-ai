import trio


async def main():
    await trio.sleep(1)
    await trio.lowlevel.checkpoint()
    pending = trio.sleep(1)
    now = trio.current_time()
    trio.run(main)
    return pending, now


# trio.sleep(1)
TEXT = "trio.sleep(1)"
