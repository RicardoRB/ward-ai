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


class B:
    @property
    def size(self):
        """The size of the box."""
        return 1

    @size.setter
    def size(self, value):
        """Set the size."""
        self._size = value

    def total(self):
        """Return the total."""
        return 2


SAMPLE = """Return the size."""
# Args:
