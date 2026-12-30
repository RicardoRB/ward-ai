class Base:
    def run(self, value):
        return value


class Child(Base):
    def run(self, value):
        return super().run(value)


class Sized:
    def run(self, size=1):
        return size


class Same(Sized):
    def run(self, size=1):
        return super().run(size)
