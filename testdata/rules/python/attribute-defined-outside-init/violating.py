class A:
    def __init__(self):
        self.a = 1

    def f(self):
        self.b = 2


class Cached:
    def __init__(self):
        self.size = 0

    def _get(self):
        self.seen = True
        return self.size

    cached = property(_get)
