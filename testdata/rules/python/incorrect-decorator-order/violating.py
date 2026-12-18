import abc
from abc import ABC, abstractmethod


class Base(ABC):
    @abstractmethod
    @property
    def name(self): ...

    @abc.abstractmethod
    @classmethod
    def build(cls): ...

    @abstractmethod
    @staticmethod
    def helper(): ...
