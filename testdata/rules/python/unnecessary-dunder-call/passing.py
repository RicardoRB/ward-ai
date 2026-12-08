value + other


class Box(list):
    def __getitem__(self, key):
        return Box(super().__getitem__(key))
