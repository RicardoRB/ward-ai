def f():
    pass
f()


def f():
    pass


import email
import email.policy

if email.policy:
    from json import JSONDecoder as Decoder
else:
    from simplejson import JSONDecoder as Decoder

try:
    import tomllib as toml
except ImportError:
    import tomli as toml

from typing import overload
import typing


@overload
def scale(x: int) -> int: ...


@overload
def scale(x: str) -> str: ...


def scale(x):
    return x


class Reader:
    @typing.overload
    def read(self, n: int) -> bytes: ...

    @typing.overload
    def read(self, n: str) -> str: ...

    def read(self, n):
        return n


bindings = Registry()


@bindings.add("c-x")
def _(event): ...


@bindings.add("c-y")
def _(event): ...


def trace(fn):
    return fn


@trace
def g():
    pass


def g():
    pass


def _():
    pass


def _():
    pass


import tarfile.open
import tarfile

print(tarfile.open)
