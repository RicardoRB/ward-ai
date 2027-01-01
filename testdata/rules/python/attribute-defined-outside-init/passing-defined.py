class Base:
    __slots__ = ("cursor",)

    def __init__(self):
        self.first, (self.second, self.third) = 1, (2, 3)
        self.left = self.right = None
        setattr(self, "named", 0)
        self.reset()

    def reset(self):
        self.total = 0
        self.load()

    def load(self):
        for self.last in range(3):
            pass


class Leaf(Base):
    def stop(self):
        self.first = self.second = 0
        self.third = 1
        self.left = 2
        self.right = 3
        self.named = 4
        self.total = 5
        self.last = 6
        self.cursor = 7

    def rewind(self):
        self.total = 0


class Hooked:
    def __init__(self):
        self.configure()

    def configure(self):
        pass


class Specific(Hooked):
    def configure(self):
        self.option = 1

    def change(self):
        self.option = 2
