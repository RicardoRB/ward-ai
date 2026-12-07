class Box:
    def reset(self):
        self = None

    @classmethod
    def make(cls):
        cls = Box
        return cls
