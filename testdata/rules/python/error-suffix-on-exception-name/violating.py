class Broken(Exception):
    pass


class Missing(KeyError):
    pass


class Slow(OSError, Mixin):
    pass
