class Point:
    __slots__ = ("x", "y")


class Single:
    __slots__ = ["one"]


class Dynamic:
    __slots__ = ["b", name]
    other = ["b", "a"]
    text = '__slots__ = ["b", "a"]'
    # __slots__ = ["b", "a"]
