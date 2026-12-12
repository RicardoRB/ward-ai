from collections.abc import Generator


def count() -> Generator[int, None, None]:
    yield 1
