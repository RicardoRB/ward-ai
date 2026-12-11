import trio
import anyio


async def waits():
    await trio.sleep(1)
    await anyio.sleep(0.5)
    await trio.lowlevel.checkpoint()
