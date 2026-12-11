import typing as t
from collections import namedtuple
from dataclasses import make_dataclass

T_handler = t.TypeVar("T_handler", bound="Handler")
ResponseClass = t.TypeVar("ResponseClass", bound="Response")


def build():
    Data = make_dataclass("Data", [("name", str)])
    Point = namedtuple("Point", ["x", "y"])
    return Data, Point
