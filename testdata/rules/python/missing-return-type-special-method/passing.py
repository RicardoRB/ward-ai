class Shape:
    def __init__(self, size: int):
        self.size = size

    def __len__(self) -> int:
        return 1

    def other(self):
        return 1


note = "def __len__(self): ..."
# def __len__(self): ...
