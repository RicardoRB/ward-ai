def a(items):
    yield from items
    for item in items:
        yield item, 1
    for item in items:
        log(item)
        yield item
    for item in items:
        yield item
    else:
        done()
    for first, second in items:
        yield first


async def b(items):
    for item in items:
        yield item

# for item in items yield item
text = "for item in items yield item"
