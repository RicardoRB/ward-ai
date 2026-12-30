from dataclasses import dataclass
from typing import Generic


# an ordinary method, no __init__
class Plain:
    def run(self):
        self.mark = 1


# an ordinary method next to setup
class Split:
    def setup(self):
        self.ready = 1

    def run(self):
        self.late = 2


# setup after its own __init__
class Built:
    def __init__(self):
        self.first = 1

    def setup(self):
        self.second = 2


# setup after the __init__ of a base
class Root:
    def __init__(self):
        self.first = 1


class Branch(Root):
    def setup(self):
        self.second = 2


# the file creates the class
class Created:
    def setup(self):
        self.value = 1


Created()


# the file creates a subclass
class Parent:
    def setup(self):
        self.value = 1


class Child(Parent):
    pass


def make():
    return Child()


# created through cls
class Factory:
    @classmethod
    def make(cls):
        return cls()

    def setup(self):
        self.value = 1


# created through the type of self
class Cloned:
    def clone(self):
        return type(self)()

    def setup(self):
        self.value = 1


# created through the class of self
class Copied:
    def copy(self):
        return self.__class__()

    def setup(self):
        self.value = 1


# an ordinary method calls setup
class Reused:
    def reset(self):
        self.setup()

    def setup(self):
        self.value = 1


# a subclass calls setup from an ordinary method
class Engine:
    def setup(self):
        self.value = 1


class Turbo(Engine):
    def restart(self):
        self.setup()


# setup called on an annotated parameter
class Job:
    def setup(self):
        self.value = 1


def launch(job: Job):
    job.setup()


# setup_cache runs apart and defines nothing
class Cached:
    def setup_cache(self):
        self.table = {}
        return self.table


# a dataclass builds its own __init__
@dataclass
class Record:
    name: str = ""

    def setup(self):
        self.title = self.name


# teardown is an ordinary method
class Closed:
    def teardown(self):
        self.done = True


# setup called on a parameter whose annotation is quoted
class Queued:
    def setup(self):
        self.value = 1


def queue(job: "Queued"):
    job.setup()


# the file creates a subclass of a generic base
class Box(Generic[T]):
    def setup(self):
        self.value = 1


class Crate(Box[int]):
    pass


Crate()


# a subclass calls the setup of the base from setup_method and from an ordinary method
class Stock:
    def setup(self):
        self.value = 1


class Shelf(Stock):
    def setup_method(self):
        self.setup()

    def refill(self):
        self.setup()
