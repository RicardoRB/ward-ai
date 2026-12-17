def a(x: Optional[int] = None, y: int | None = None, z: Any = None):
    pass


def b(x: "int" = None, y: int = 0, z=None, w: Foo = None, v: Union[int, None] = None):
    pass

# x: int = None
text = "x: int = None"
