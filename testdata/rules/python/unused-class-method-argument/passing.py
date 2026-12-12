class Plain:
    @classmethod
    def build(cls, used, _other):
        return cls(used)

    @classmethod
    def free(cls, value):
        return value

    def run(self, unused):
        return 1


# def build(cls, unused): return cls
TEXT = "def build(cls, unused): return cls"
