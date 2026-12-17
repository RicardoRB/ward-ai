class Plain:
    def run(self, used, _other):
        return used

    def stub(self, value):
        pass

    def __exit__(self, kind, value, trace):
        return False


class Derived(Base):
    def run(self, used, unused):
        return used


# def run(self, unused): return 1
TEXT = "def run(self, unused): return 1"
