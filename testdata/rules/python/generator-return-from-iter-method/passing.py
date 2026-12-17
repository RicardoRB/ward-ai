from typing import Iterator, Generator


class Box:
    def __iter__(self) -> Iterator[int]:
        return iter([])

    def items(self) -> Generator[int]:
        return iter([])

    def __aiter__(self) -> Iterator[int]:
        return iter([])


text = "def __iter__(self) -> Generator: pass"
# def __iter__(self) -> Generator: pass
