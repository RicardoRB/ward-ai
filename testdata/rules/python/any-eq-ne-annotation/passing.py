from typing import Any


class Point:
    def __eq__(self, other: object) -> bool:
        return True

    def __lt__(self, other: Any) -> bool:
        return True

    def method(self, other: Any) -> bool:
        return True
