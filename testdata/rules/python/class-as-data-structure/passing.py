class Point:
    def __init__(self, x, y):
        self.x = x
        self.y = y + 1


class Single:
    def __init__(self, x):
        self.x = x


class Rich:
    def __init__(self, x, y):
        self.x = x
        self.y = y

    def total(self):
        return self.x + self.y


class Derived(Base):
    def __init__(self, x, y):
        self.x = x
        self.y = y


# class Point: pass
TEXT = "class Point: pass"
