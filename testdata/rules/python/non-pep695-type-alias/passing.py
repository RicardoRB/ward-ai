from typing import TypeAlias, override

type Names = list[str]
Legacy: int = 3

# Old: TypeAlias = list[str]
TEXT = "Old: TypeAlias = list[str]"


class Base:
    @override
    def run(self) -> None: ...
