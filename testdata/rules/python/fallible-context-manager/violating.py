import contextlib
from contextlib import asynccontextmanager, contextmanager


@contextmanager
def opened(path):
    handle = open(path)
    yield handle
    handle.close()


@contextlib.contextmanager
def locked(lock):
    lock.acquire()
    yield
    lock.release()


@asynccontextmanager
async def session(factory):
    client = await factory()
    yield client
    await client.close()


@contextmanager
def branched(flag, resource):
    if flag:
        yield resource
    resource.close()
