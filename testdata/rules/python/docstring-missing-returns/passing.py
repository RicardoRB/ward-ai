def google(x):
    """Add one.

    Args:
        x: value.

    Returns:
        int: the sum.

    """
    return x + 1


def numpy(x):
    """Add one.

    Parameters
    ----------
    x : int
        The value.

    Returns
    -------
    int
        The sum.

    """
    return x + 1


def plain(x):
    """Add the value without sections."""
    return x + 1


def counts(x):
    """Count.

    Args:
        x: value.

    Yields:
        int: each step.

    """
    yield x


def nothing(x):
    """Print.

    Args:
        x: value.

    """
    print(x)
    return None


class C:
    @property
    def size(self):
        """The size.

        Args:
            none: unused.

        """
        return 1

    def stub(self, x):
        """Add.

        Args:
            x: value.

        """
        raise NotImplementedError


SAMPLE = """Add.

    Args:
        x: value.

    """
# Args:
