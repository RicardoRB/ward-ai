print(missing)
def f():
    return also_missing


def after_alias():
    type Local = int
    return never_defined
