import contextlib
import typing
from collections.abc import AsyncIterator, Iterator
from contextlib import asynccontextmanager, contextmanager


@contextmanager
def plain() -> Iterator[int]:
    yield 1


@contextlib.contextmanager
def qualified() -> typing.Iterator[None]:
    yield


@asynccontextmanager
async def asynchronous() -> AsyncIterator[str]:
    yield "a"
