import asyncio


async def wait(state):
    await state.event.wait()
    while not state.ready:
        await asyncio.sleep(1)
        state.poll()
    while not state.ready:
        await state.poll()
    # while not state.ready: await asyncio.sleep(1)
    _text = "while not state.ready: await asyncio.sleep(1)"
