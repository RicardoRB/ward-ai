class Base:
    def run(self, value):
        return value


class Child(Base):
    def run(self, value):
        return super().run(value) + 1


class Failure(Exception):
    def __init__(self, reason: str) -> None:
        super().__init__(reason)


class Sized:
    def run(self, size=1, /):
        return size

    def go(self, size=1):
        return size


class Larger(Sized):
    def run(self, size=2, /):
        return super().run(size)

    def go(self, size=3):
        return super().go(size)
