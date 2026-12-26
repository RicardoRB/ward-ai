def f(a, *, b):
    return a


f(1)


def ask(method, *, headers, identity):
    return method, headers, identity


ask("…", headers="é")
