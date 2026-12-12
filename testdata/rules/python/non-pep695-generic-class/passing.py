from typing import Generic, Protocol, TypeVar, override

T = TypeVar("T")


class Box[Item]:
    pass


class Plain(dict):
    @override
    def get(self, key, default=None):
        return super().get(key, default)


class Wrapper(Generic):
    pass

# class Old(Generic[T]): pass
TEXT = "class Old(Generic[T]): pass"
