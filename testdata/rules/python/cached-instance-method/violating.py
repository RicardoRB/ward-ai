import functools
class K:
    @functools.lru_cache
    def m(self):
        return 1


from functools import cache


class Shade:
    @cache
    def label(self):
        return 1


from app.base import Enum


class Own(Enum):
    @cache
    def label(self):
        return 1
