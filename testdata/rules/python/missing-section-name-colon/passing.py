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


def numpy_with_bare(x):
    """Add.

    Parameters
    ----------
    x : int

    Notes
        Indented prose.

    """
    return x


def flush_prose(x):
    """Add.

    Example
    is a word that starts a flush line.

    """
    return x


SAMPLE = """Add.

    Args
        x: value.

    Returns
        int: sum.

    """
# Args
