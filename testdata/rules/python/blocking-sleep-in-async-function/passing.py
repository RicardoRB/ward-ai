import asyncio
import time


def plain():
    time.sleep(1)


async def waits():
    await asyncio.sleep(1)


async def outer():
    def inner():
        time.sleep(1)

    return inner
