import abc
import typing as t
from dataclasses import dataclass


class Base:
    def __init__(self):
        self.phase = 0


class Middle(Base):
    def advance(self):
        self.phase = 1
        self.stage = 2


class Explicit(object):
    def run(self):
        self.mark = 1


class Shaped(abc.ABC, t.Generic[int]):
    def run(self):
        self.mark = 1


class Failure(ValueError):
    def explain(self):
        self.detail = "no"


@dataclass(frozen=False)
class Row:
    name: str = ""

    def rename(self):
        self.title = self.name


class Meta(metaclass=abc.ABCMeta):
    def run(self):
        self.mark = 1


from abc import ABC as Root


class Rooted(Root):
    def run(self):
        self.mark = 1


def unrelated():
    from project.base import Root

    return Root
