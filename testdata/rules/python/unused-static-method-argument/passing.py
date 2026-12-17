class Plain:
    @staticmethod
    def build(used, _other):
        return used

    @staticmethod
    def stub(value):
        ...


# def build(unused): return 1
TEXT = "def build(unused): return 1"
