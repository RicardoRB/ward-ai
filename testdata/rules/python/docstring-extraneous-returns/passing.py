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


def stub(x):
    """Add.

    Args:
        x: value.

    Returns:
        int: the sum.

    """
    ...


def fails(x):
    """Add.

    Args:
        x: value.

    Returns:
        int: the sum.

    Raises:
        ValueError: always.

    """
    raise ValueError("no")


def generator(x):
    """Add.

    Args:
        x: value.

    Returns:
        int: the sum.

    """
    yield x


SAMPLE = """Add.

    Args:
        x: value.

    Returns:
        int: the sum.

    """
# Args:
