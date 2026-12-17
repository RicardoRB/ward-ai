class Tag:
    __slots__ = ("owner",)

    key: str = ""
    weight: int = 3

    def __init__(self, owner):
        self.owner = owner
