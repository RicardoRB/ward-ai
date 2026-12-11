head, *tail = [1, 2, 3]


def f(*a, **k):
    return a, k


def run(m):
    f(*m.args, **m.kwargs, extra=m)
# *head, *tail = [1, 2, 3]
_quoted = '*head, *tail = [1, 2, 3]'
