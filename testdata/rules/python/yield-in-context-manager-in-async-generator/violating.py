async def lines(path):
    with open(path) as handle:
        yield handle.readline()


async def connections(pool):
    async with pool.acquire() as connection:
        yield connection


import not_contextlib
from contextlib import contextmanager


@not_contextlib.asynccontextmanager
async def other_library(pool):
    async with pool.acquire() as connection:
        yield connection


@contextmanager
async def wrong_decorator(path):
    with open(path) as handle:
        yield handle
