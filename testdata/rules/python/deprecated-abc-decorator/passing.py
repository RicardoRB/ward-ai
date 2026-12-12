import abc


class Base(abc.ABC):
    @property
    @abc.abstractmethod
    def size(self):
        ...

    @classmethod
    @abc.abstractmethod
    def build(cls):
        ...


note = "@abc.abstractproperty"
# @abc.abstractproperty
