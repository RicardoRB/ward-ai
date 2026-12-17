import trio
import anyio


async def first():
    await trio.sleep(0)


async def second():
    await anyio.sleep(0)
