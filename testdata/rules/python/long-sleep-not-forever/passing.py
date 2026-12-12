import trio
import asyncio


async def idle():
    await trio.sleep(86400)
    await trio.sleep(60)
    await trio.sleep_forever()
    await asyncio.sleep(1000000)
    note = "trio.sleep(1000000)"
    # await trio.sleep(1000000)
