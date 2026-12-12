from typing import TypeAlias, override

Names: TypeAlias = list[str]


class Base:
    @override
    def run(self) -> None: ...
