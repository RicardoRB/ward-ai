class Box(Base, Generic[T]):
    pass


class Pair(Generic[T], metaclass=Meta):
    pass


class Solo(Generic[T]):
    pass

# class Box(Generic[T], Base): pass
_quoted = 'class Box(Generic[T], Base): pass'
