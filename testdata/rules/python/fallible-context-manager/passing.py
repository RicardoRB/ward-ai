from contextlib import contextmanager


@contextmanager
def guarded(path):
    handle = open(path)
    try:
        yield handle
    finally:
        handle.close()


@contextmanager
def caught(resource):
    try:
        yield resource
    except ValueError:
        resource.reset()
    resource.close()


@contextmanager
def nested(path):
    with open(path) as handle:
        yield handle
        print("after")


@contextmanager
def last(resource):
    resource.open()
    yield resource


@contextmanager
def inner_generator(items):
    def numbers():
        yield 1
        print("after")

    yield list(numbers())


def plain_generator(items):
    yield 1
    print("after")


@contextmanager
def after_handler(resource):
    try:
        resource.open()
    finally:
        resource.note()
    yield resource
