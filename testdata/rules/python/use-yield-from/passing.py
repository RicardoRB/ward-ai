def numbers(items):
    yield from items


async def stream(items):
    for item in items:
        yield item
