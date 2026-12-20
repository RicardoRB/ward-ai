from typing import ClassVar
import typing


class Box:
    shared: ClassVar[list] = []
    other: typing.ClassVar[dict] = {}
    __slots__ = []
    size = 0
    name = "box"
    pair = (1, 2)

    def __init__(self):
        self.items = []
        local = []


items = []
# class Box: items = []
_text = "class Box: items = []"


import typing as t


class Registry:
    decorators: t.ClassVar[list[int]] = []
    options: t.ClassVar[dict[str, int]] = {}


from dataclasses import dataclass, field
from pydantic import BaseModel, ConfigDict
import pydantic
from pydantic_settings import BaseSettings
from sqlmodel import SQLModel


class Settings(BaseModel):
    tags: list[str] = []
    model_config = ConfigDict(extra="forbid")


class Qualified(pydantic.BaseModel):
    names: dict[str, int] = {}
    seen: set[str] = set()


class Environment(BaseSettings):
    hosts: list[str] = []


class Row(SQLModel):
    labels: list[str] = []


class Child(Settings):
    more: list[str] = []


class Configured:
    model_config = {"extra": "forbid"}


@dataclass
class Record:
    tags: list = field(default_factory=list)
    other: dict = field(default_factory=dict)


class Admin:
    class Media:
        css: ClassVar = {"all": ("css/admin.css",)}
        scripts: typing.ClassVar = []


def make():
    class Inner(BaseModel):
        tags: list = []

    return Inner


class Outer:
    class Base(BaseModel):
        pass

    class Inner(Base):
        tags: list[str] = []

    class Deeper(Inner):
        names = {}


class Elsewhere(Outer.Inner):
    more: list = []
