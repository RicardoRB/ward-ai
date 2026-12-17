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


def documented(x):
    """Check.

    Args:
        x: value.

    Raises:
        ValueError: when bad.

    """
    raise ValueError("bad")


def guarded(x):
    """Check.

    Args:
        x: value.

    """
    try:
        raise ValueError("bad")
    except ValueError:
        return None


def other(x):
    """Check.

    Args:
        x: value.

    """
    try:
        return x
    except ValueError as exc:
        raise
    raise exc
    raise NotImplementedError


def plain(x):
    """Check without sections."""
    raise ValueError("bad")


SAMPLE = """Check.

    Args:
        x: value.

    """
# Args:
