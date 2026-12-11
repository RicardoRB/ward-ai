class Base:
    def run(self, value):
        return value


class Child(Base):
    def run(self, value):
        return super().run(value) + 1


class Failure(Exception):
    def __init__(self, reason: str) -> None:
        super().__init__(reason)
