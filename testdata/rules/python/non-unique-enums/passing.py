from enum import Enum, auto

class Color(Enum):
    RED = 1
    GREEN = 2

class Mode(Enum):
    A = auto()
    B = auto()

class Plain:
    X = 1
    Y = 1

# class A(Enum): X = 1; Y = 1
_quoted = 'class A(Enum): X = 1; Y = 1'
