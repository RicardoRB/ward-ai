import asyncio


async def work():
    asyncio.create_task(other())
    asyncio.ensure_future(other())
