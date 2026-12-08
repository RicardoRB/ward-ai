value + other


class Box(list):
    def __getitem__(self, key):
        return Box(super().__getitem__(key))


def stdout():
    """Use :func:`str(out) <pkg.Matcher.__str__()>` to reconstruct stdout."""
    return ""
