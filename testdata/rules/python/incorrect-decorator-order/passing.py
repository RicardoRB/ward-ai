import functools
from abc import ABC, abstractmethod


class Base(ABC):
    @property
    @abstractmethod
    def name(self): ...

    @classmethod
    @abstractmethod
    def build(cls): ...

    @abstractmethod
    def plain(self): ...

    @abstractmethod
    @functools.cache
    def cached(self): ...

    @staticmethod
    def helper(): ...
