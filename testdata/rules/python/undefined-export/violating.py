__all__ = ["missing"]


class Lazy:
    def __getattr__(self, name):
        return name
