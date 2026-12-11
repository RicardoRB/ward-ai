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
