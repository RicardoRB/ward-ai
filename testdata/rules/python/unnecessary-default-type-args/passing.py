from collections.abc import AsyncGenerator, Generator
from typing import ReadOnly


def count() -> Generator[int]:
    yield 1


def sends() -> Generator[int, str, None]:
    yield 1


async def ticks() -> AsyncGenerator[int, str]:
    yield 1

# def count() -> Generator[int, None, None]
TEXT = "def count() -> Generator[int, None, None]"
