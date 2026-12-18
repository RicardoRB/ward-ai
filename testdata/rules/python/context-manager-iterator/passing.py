import contextlib
from collections.abc import AsyncGenerator, Generator, Iterator
from contextlib import asynccontextmanager, contextmanager


@contextmanager
def generator() -> Generator[int, None, None]:
    yield 1


@asynccontextmanager
async def asynchronous() -> AsyncGenerator[str, None]:
    yield "a"


def plain_iterator() -> Iterator[int]:
    yield 1


@contextlib.contextmanager
def unannotated():
    yield
