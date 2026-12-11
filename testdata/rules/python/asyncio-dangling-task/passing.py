import asyncio

tasks = set()


async def work():
    task = asyncio.create_task(other())
    tasks.add(task)
    await asyncio.create_task(other())
    return asyncio.ensure_future(other())
