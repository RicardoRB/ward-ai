def run():
    """Run it."""
    return 1


def outer():
    """Define a helper."""

    def inner():
        return 1

    return inner


def last():
    """Nothing follows but a blank line."""


TEXT = '''def run():
    """Run it."""

    return 1'''


def long_doc():
    """
    Summary.

    More text.
    """
    return 1
