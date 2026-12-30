any(x for x in y)
total = sum(x for x in y)
# any([x for x in y])
_quoted = 'any([x for x in y])'


async def gather(items, fetch, stream):
    found = any([await fetch(item) for item in items])
    total = sum([len(await fetch(item)) for item in items])
    biggest = max([item async for item in stream])
    return found, total, biggest, list([item async for item in stream if item])
