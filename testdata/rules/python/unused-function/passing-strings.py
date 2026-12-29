def read_by_getattr():
    return 1


def read_by_hasattr():
    return 2


def written_by_setattr():
    return 3


def removed_by_delattr():
    return 4


def exported_by_all():
    return 5


__all__ = ["exported_by_all"]


def run(target):
    getattr(target, "read_by_getattr")
    hasattr(target, "read_by_hasattr")
    setattr(target, "written_by_setattr", 1)
    delattr(target, "removed_by_delattr")


run(object())


def only_named_by_plain_string():
    return 6


def only_named_by_call_string():
    return 7


def only_named_by_dotted_call_string():
    return 8


def named_by_padded_string():
    return 9


def named_by_string_in_another_function():
    return 10


def configure(loader):
    loader.load("only_named_by_plain_string")
    loader.load('only_named_by_call_string("a", "b")')
    loader.load("package.module:only_named_by_dotted_call_string()")
    loader.load(" named_by_padded_string () ")


def helper_names():
    return ["named_by_string_in_another_function"]


configure(object())
helper_names()


class Plugins:
    hooks = {"start": "named_in_a_class_body"}


def named_in_a_class_body():
    return 11


Plugins()
