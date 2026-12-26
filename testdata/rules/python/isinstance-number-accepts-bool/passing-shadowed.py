def isinstance(value, kind):
    return True


def local_isinstance(value):
    if not isinstance(value, int):
        raise ValueError("value")


def all(values):
    return True


def quantifies_with_a_function_of_the_module(values):
    return all(isinstance(z, int) for z in values)
