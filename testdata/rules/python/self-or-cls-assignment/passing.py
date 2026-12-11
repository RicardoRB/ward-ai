class A:
    def a(self):
        self.value = 1
        other = self

    @staticmethod
    def b(self):
        self = 1

    def c(self):
        def inner(self):
            self = 1


def f(self):
    self = 1

# self = other
text = "self = other"
