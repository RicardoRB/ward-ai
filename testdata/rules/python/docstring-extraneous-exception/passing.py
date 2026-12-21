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


def raises(x):
    """Check.

    Raises:
        ValueError: when bad.

    """
    raise ValueError("bad")


def reraises(x):
    """Check.

    Raises:
        ValueError: when bad.

    """
    try:
        return x
    except KeyError as exc:
        raise exc


SAMPLE = """Check.

    Raises:
        ValueError: when bad.

    """
# Raises:
def raises(x):
    """Check.

    Raises:
        ValueError: when bad.
        KeyError: when absent.

    """
    if x:
        raise ValueError(x)
    raise KeyError(x)
