import asyncio
import asyncio as aio
from asyncio import get_event_loop


async def direct():
    loop = asyncio.get_event_loop()
    return loop


async def through_alias():
    return aio.get_event_loop()


async def imported_name():
    return get_event_loop().time()


class Service:
    async def start(self):
        asyncio.get_event_loop().call_soon(print)
