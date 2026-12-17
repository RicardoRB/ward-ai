import asyncio


async def wait(state):
    while not state.ready:
        await asyncio.sleep(1)
