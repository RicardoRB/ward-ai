import dataclasses

import quiet_peer
from quiet_peer import shared_unread


class Quiet:
    pass


def on_instance():
    record = Quiet()
    record.never_read = 1


shared_unread.never_read_imported = 1
quiet_peer.never_read_module = 1
Quiet.never_read_class = 1


class OnlyWrites:
    def __init__(self, values, key):
        self.__dict__.update(values)
        self.__dict__[key] = 1
        self.__dict__["spelled_key"] = 1
        vars(self)[key] = 1
        setattr(self, key, 1)
        del self.__dict__[key]
        self.beside_writes = 1

    def has_one(self):
        return "other_key" in self.__dict__ or self.__dict__.get("third_key")


class OnlyLiterals:
    def __init__(self):
        self.beside_literals = 1

    def read(self):
        return getattr(self, "fixed_name"), vars(self)["fixed_key"], object.__getattribute__(self, "fixed_other")


class OnlyInstanceDict:
    pass


OnlyInstanceDict.class_beside_instance_dict = 1


def dump_instance():
    return vars(OnlyInstanceDict())


class Sibling:
    pass


class ReadSibling(Sibling):
    def dump(self):
        return vars(self)


class UnreadSibling(Sibling):
    def __init__(self):
        self.on_unread_sibling = 1


@dataclasses.dataclass
class Data:
    declared: int = 0


def as_dict():
    data = Data()
    data.declared = 5
    data.undeclared = 1
    return dataclasses.asdict(data)


def reads_something_unknown(value, name):
    return getattr(value, name), vars(value), vars()
