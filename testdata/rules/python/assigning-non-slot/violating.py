class A:
    __slots__ = ('a',)

    def f(self):
        self.b = 1


class Forwarding:
    __slots__ = ("item",)

    def __setattr__(self, name, value):
        super().__setattr__(name, value)

    def put(self):
        self.other = 1


class Checked:
    __slots__ = ("item",)

    def __setattr__(self, name, value):
        if value is None:
            raise ValueError(name)
        super().__setattr__(name, value)

    def put(self):
        self.other = 1
