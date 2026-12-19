class Shape:
    @classmethod
    def build(cls, size: int) -> "Shape":
        return cls()

    @staticmethod
    def helper():
        return 1

    def method(self) -> int:
        """Method."""
        return 1


note = "@classmethod def build(cls): ..."
# @classmethod
# def build(cls): ...
