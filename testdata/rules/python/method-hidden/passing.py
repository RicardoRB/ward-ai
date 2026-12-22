import functools
from functools import cached_property

from sqlalchemy.ext import declarative
from sqlalchemy.ext.declarative import declared_attr
from sqlalchemy.ext.hybrid import hybrid_property


class A:
    def x(self):
        return 1

    y = 2


class Box:
    def __init__(self, size):
        self.size = size

    @property
    def size(self):
        return self._size

    @size.setter
    def size(self, value):
        self._size = value


class Meter:
    @property
    def reading(self):
        return self._reading

    @reading.setter
    def reading(self, value):
        self._reading = value

    @reading.deleter
    def reading(self):
        del self._reading


class Address(Base):
    @declared_attr
    def owner_id(cls):
        owner_id = Column(ForeignKey("owner.id"))
        return owner_id

    def link(cls_self, owner):
        cls_self.owner_cache = owner


def build():
    class Tagged(Base):
        @declared_attr
        def kind(cls):
            return Column(String)

    return Tagged


class Tagged(Base):
    kind = Column(String)


class Addressed:
    @declarative.declared_attr
    def zone(cls):
        return Column(String)

    @declared_attr.directive
    def shard(cls):
        return "a"

    @hybrid_property
    def label(self):
        return self._label

    @label.setter
    def label(self, value):
        self._label = value.lower()

    @cached_property
    def digest(self):
        return hash(self._label)

    @functools.cached_property
    def length(self):
        return len(self._label)

    def move(self, value):
        self.label, self.zone = value.split("@", 1)
        self.shard = "b"
        self.digest = 0
        self.length = 0
