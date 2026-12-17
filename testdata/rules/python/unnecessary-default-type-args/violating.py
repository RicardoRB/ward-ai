from collections.abc import AsyncGenerator, Generator
from typing import ReadOnly


def count() -> Generator[int, None, None]:
    yield 1


async def ticks() -> AsyncGenerator[int, None]:
    yield 1
