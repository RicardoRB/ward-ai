def fail(value):
    raise ValueError("bad value %s" % value)


class Err(Exception):
    def __init__(self, msg, params=None):
        super().__init__(msg)
        self.params = params


def lookup(bit):
    raise Err("Failed lookup for key [%s]", (bit,))
# raise ValueError("bad value %s", value)
_quoted = 'raise ValueError("bad value %s", value)'
