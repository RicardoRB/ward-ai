class Shape:
    @classmethod
    def build(cls, size: int):
        return cls()

    @staticmethod
    @classmethod
    def twice(cls):
        return cls
