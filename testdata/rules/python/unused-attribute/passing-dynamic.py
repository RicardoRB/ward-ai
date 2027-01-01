import inspect
import json
from inspect import getmembers

import dynamic_peer
from dynamic_peer import ListedElsewhere, RemoteBase, RemoteRecord, RemoteReport, shared_state, shared_viewed


class Dumped:
    def dump(self):
        return dict(self.__dict__)


def from_a_dict_method():
    record = Dumped()
    record.via_own_dict = 2


class Serialized:
    pass


def from_vars():
    record = Serialized()
    record.via_vars = 5
    return json.dumps(vars(record))


class Fetched:
    pass


def from_getattr(name):
    record = Fetched()
    record.via_getattr = 6
    return getattr(record, name)


class Probed:
    pass


def from_hasattr(record: Probed, suffix):
    record.via_hasattr = 6
    return hasattr(record, "field_" + suffix)


class Formatted:
    pass


def from_an_fstring(suffix):
    record = Formatted()
    record.via_fstring = 6
    return getattr(record, f"field_{suffix}", None)


class Listed:
    pass


def from_getmembers():
    record = Listed()
    record.via_getmembers = 1
    return inspect.getmembers(record)


class Imported:
    pass


def from_imported_getmembers():
    record = Imported()
    record.via_imported_getmembers = 1
    return getmembers(record)


class Fetching:
    pass


def from_getattribute(name):
    record = Fetching()
    record.via_getattribute = 1
    return record.__getattribute__(name)


class Objected:
    pass


def from_object_getattribute(record: Objected, name):
    record.via_object_getattribute = 1
    return object.__getattribute__(record, name)


class Narrowed:
    pass


def from_a_narrowed_value(value):
    if isinstance(value, Narrowed):
        value.via_narrowed = 1
        return value.__dict__


class Behind:
    pass


def from_a_local_namespace():
    record = Behind()
    record.via_local_namespace = 1
    namespace = record.__dict__
    return namespace


class Looked:
    pass


def from_a_lookup(key):
    record = Looked()
    record.via_lookup = 1
    return record.__dict__.get(key), vars(record)[key]


class Intercepts:
    def __setattr__(self, name, value):
        object.__setattr__(self, name, value)


class Watches:
    def __getattribute__(self, name):
        return object.__getattribute__(self, name)


class Borrowed:
    __setattr__ = object.__setattr__


def on_intercepted():
    first = Intercepts()
    first.via_setattr_hook = 4
    second = Watches()
    second.via_getattribute_hook = 4
    third = Borrowed()
    third.via_assigned_hook = 4


class Returns:
    def __init__(self):
        self.via_self_vars = 1

    def dump(self):
        return vars(self)


class Nested:
    def __init__(self):
        self.via_nested_reader = 1

    def dump(self):
        def inner():
            return self.__dict__

        return inner()


class Comprehends:
    def __init__(self):
        self.via_comprehension = 1

    def dump(self, names):
        return {name: getattr(self, name) for name in names}


class Registry:
    @classmethod
    def configure(cls):
        cls.via_cls_getattr = 1

    @classmethod
    def read(cls, name):
        return getattr(cls, name)


class Options:
    def __init__(self):
        self.via_type_self = 1

    def load(self, name):
        self.__class__.via_class_of_self = 2
        return getattr(self, name), vars(type(self))


class Constants:
    pass


Constants.via_class_vars = 1


def read_constants():
    return vars(Constants)


class ReadsInBase:
    def keys(self):
        return self.__dict__.keys()


class StoresInChild(ReadsInBase):
    def __init__(self):
        self.via_base_reader = 1


def on_child():
    record = StoresInChild()
    record.via_base_reader_outside = 1


class StoresInBase:
    def __init__(self):
        self.via_derived_reader = 1


class ReadsInChild(StoresInBase):
    def keys(self):
        return vars(self)


class Mixin:
    def keys(self):
        return vars(self)


class Stored:
    def __init__(self):
        self.via_mixin_reader = 1


class Combined(Stored, Mixin):
    pass


class LocalChild(RemoteBase):
    def __init__(self):
        self.via_remote_base = 1


def on_remote_base():
    record = LocalChild()
    record.via_remote_base_outside = 1


def on_remote_reader(name):
    record = RemoteReport()
    record.via_remote_child_reader = 1
    other = RemoteRecord()
    getattr(other, name)


shared_state.via_imported_reader = 1
shared_viewed.via_vars_in_another_file = 1
ListedElsewhere().via_members_in_another_file = 1


def read_state(name):
    return getattr(shared_state, name)


dynamic_peer.via_module_dict = 1


def read_peer():
    return dynamic_peer.__dict__
