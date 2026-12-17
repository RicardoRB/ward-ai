class A:
    def __init__(self):
        self.value = 1

    def run(self):
        yield 1

    def __new__(cls):
        def inner():
            yield 1
        return inner


def __init__():
    yield 1

# yield 1
text = "yield 1"
