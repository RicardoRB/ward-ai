import abc


def greet(name, _ignored):
    return name


def stub(value):
    ...


def todo(value):
    raise NotImplementedError


def formatted(value):
    return f"{value}"


def inspect(value, other):
    return locals()


@decorate
def callback(event):
    return 1


# def commented(unused): return 1
TEXT = "def quoted(unused): return 1"
