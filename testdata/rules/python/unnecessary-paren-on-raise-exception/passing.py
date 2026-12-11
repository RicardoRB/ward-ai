def f():
    raise ValueError


def g():
    raise ValueError('bad')


def h():
    raise build_error()

# raise ValueError()
_quoted = 'raise ValueError()'
