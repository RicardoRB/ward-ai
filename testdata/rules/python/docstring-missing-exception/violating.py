def a(x):
    """Check.

    Args:
        x: value.

    """
    if x:
        raise ValueError("bad")
    raise errors.CustomError
