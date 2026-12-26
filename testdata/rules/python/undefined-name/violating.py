print(missing)
def f():
    return also_missing


def after_alias():
    type Local = int
    return never_defined


def inside_fields(text):
    first = f"{b'=' + missing_bytes}"
    second = f"{str(f'{missing_inner}')}"
    third = f"{text:{missing_width}} {1_000 + missing_after_number}"
    return first, second, third


def inside_with():
    with (open(missing_path) as handle):
        return handle


class GenericBody:
    Default = int

    def body[T = Default](self, item: T) -> T:
        return item, Default
