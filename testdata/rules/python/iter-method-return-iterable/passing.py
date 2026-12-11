from typing import Iterator, Iterable


class Box:
    def __iter__(self) -> Iterator[int]:
        return iter([])

    def items(self) -> Iterable[int]:
        return iter([])

    def __aiter__(self) -> Iterator[int]:
        return iter([])


text = "def __iter__(self) -> Iterable: pass"
# def __iter__(self) -> Iterable: pass
