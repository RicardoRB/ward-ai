async def lines(path):
    with open(path) as handle:
        data = handle.readline()
    yield data


def plain(path):
    with open(path) as handle:
        yield handle.readline()


async def inner(path):
    with open(path) as handle:
        def make():
            yield 1
        return make


import contextlib
import pytest
import pytest_asyncio
from contextlib import asynccontextmanager
from contextlib import asynccontextmanager as managed
from pytest import fixture


@asynccontextmanager
async def guarded(lock):
    async with lock:
        yield


@contextlib.asynccontextmanager
async def qualified(path):
    with open(path) as handle:
        yield handle


@managed
async def renamed(pool):
    async with pool.acquire() as connection:
        yield connection


@pytest.fixture
async def client(app):
    async with app.client() as session:
        yield session


@pytest.fixture(scope="session")
async def database(engine):
    async with engine.begin() as connection:
        yield connection


@pytest_asyncio.fixture
async def cache(store):
    async with store.open() as handle:
        yield handle


@fixture(autouse=True)
async def reset(store):
    async with store.lock():
        yield
