import collections
import threading
from abc import ABC

from project import models
from project.base import Base
from project.wrappers import register


class Alone(Missing):
    def run(self):
        self.mark = 1


class Panel(Base):
    def resize(self):
        self.width = 10


class Record(models.Model):
    def publish(self):
        self.visible = True


class Shadowed:
    def __init__(self):
        self.phase = 0


class Child(models.Shadowed):
    def stop(self):
        self.phase = 2
        self.stopped = True


class Worker(threading.Thread):
    def stop(self):
        self.daemon = True


class Index(collections.OrderedDict):
    def mark(self):
        self.dirty = True


class Failed(OSError):
    def note(self):
        self.filename = "x"


class Wrapped(Exception):
    def note(self):
        self.args = ("x",)


class Built(make_base()):
    def run(self):
        self.mark = 1


class Mixed(Shadowed, Base):
    def run(self):
        self.mark = 1


class Deeper(Panel):
    def run(self):
        self.mark = 1


if ABC:
    class Choice:
        pass
else:
    class Choice(Base):
        pass


class Chosen(Choice):
    def run(self):
        self.mark = 1


@register
class Plugin:
    def run(self):
        self.mark = 1


class Keyed(ABC, flavour="x"):
    def run(self):
        self.mark = 1


class Proxy:
    def __setattr__(self, name, value):
        object.__setattr__(self, name, value)

    def run(self):
        self.mark = 1


class Loaded:
    def __init__(self, values):
        for key, value in values.items():
            setattr(self, key, value)

    def run(self):
        self.mark = 1


class Updated:
    def __init__(self, values):
        self.__dict__.update(values)

    def run(self):
        self.mark = 1


from project.base import Base as Origin


class Derived(Origin):
    def run(self):
        self.mark = 1


def unrelated_import():
    from abc import ABC as Origin

    return Origin
