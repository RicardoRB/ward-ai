import asyncio


async def fetch():
    await asyncio.sleep(1)


async def stream():
    yield 1


async def each(items):
    async for item in items:
        print(item)


async def outer():
    async def inner():
        await asyncio.sleep(1)
    return inner


async def stub():
    ...


@decorate
async def routed():
    return 1


class Derived(Base):
    async def load(self):
        return 2


# async def fetch(): return 1
TEXT = "async def fetch(): return 1"
