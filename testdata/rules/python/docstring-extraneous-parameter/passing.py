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


def keywords(x, **options):
    """Add.

    Args:
        x: value.
        verbose: an option read from the keywords.

    """
    print(x, options)


def numpy_pair(x, y, *rest):
    """Add.

    Parameters
    ----------
    x, y : int
        The values.
    *rest
        More values.

    """
    print(x, y, rest)


SAMPLE = """Add.

    Args:
        x: value.
        y: other.

    """
# Args:
