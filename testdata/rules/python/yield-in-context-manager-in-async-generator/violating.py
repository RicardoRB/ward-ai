async def lines(path):
    with open(path) as handle:
        yield handle.readline()


async def connections(pool):
    async with pool.acquire() as connection:
        yield connection
