class Thing:
    def __init__(self):
        pass

    def __repr__(self):
        return "x"

    def _private(self):
        pass

    def __mangled(self):
        pass


def __helper__():
    pass


class Child(Base):
    @override
    def __adapt__(self):
        return 1
