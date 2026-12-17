import trio
import anyio


async def idle():
    await trio.sleep(86401)
    await trio.sleep(1000000)
    await anyio.sleep(100000)
