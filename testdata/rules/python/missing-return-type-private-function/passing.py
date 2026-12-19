def _helper(value: int) -> int:
    return value


class Shape:
    def __init__(self):
        self.size = 1

    def __len__(self) -> int:
        return 1

    def public(self) -> int:
        """Public."""
        return 1


note = "def _helper(value): ..."
# def _helper(value): ...
