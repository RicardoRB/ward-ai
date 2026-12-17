class Shape:
    @staticmethod
    def helper(size: int) -> int:
        return size

    @classmethod
    def build(cls):
        return cls()


note = "@staticmethod def helper(): ..."
# @staticmethod
