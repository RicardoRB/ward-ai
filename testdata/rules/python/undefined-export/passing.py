import os
__all__ = ["os", "lazy"]


def __getattr__(name):
    return name
