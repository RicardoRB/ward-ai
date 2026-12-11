class A:
    @property
    def a(self):
        return 1

    @property
    def b(self):
        yield 1

    @property
    def c(self):
        raise NotImplementedError

    @property
    def d(self):
        pass

    @property
    def e(self):
        """Doc."""

    @property
    @abstractmethod
    def f(self):
        log()

    @a.setter
    def a(self, value):
        self._a = value

    @property
    def g(self):
        ...

# @property
text = "@property"
