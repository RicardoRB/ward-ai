class A:
    __slots__ = ('a',)

    def f(self):
        self.a = 1


class Stored:
    __slots__ = ("values",)

    def __setattr__(self, name, value):
        if name == "values":
            object.__setattr__(self, name, value)
        else:
            self.values[name] = value

    def put(self):
        self.other = 1
