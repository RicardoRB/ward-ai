import abc
from abc import abstractproperty


class Base(abc.ABC):
    @abc.abstractproperty
    def size(self):
        ...

    @abstractproperty
    def name(self):
        ...

    @abc.abstractclassmethod
    def build(cls):
        ...
