import typing


def load(path):
    """Load the file at path."""


class Box:
    """Loads nothing, and a class summary is not checked."""

    @property
    def size(self):
        """Returns the size."""
        return 1

    @typing.override
    def run(self):
        """Runs the box."""


def test_it():
    """Checks it."""


def status():
    """Status of the run."""

# """Loads the file."""
TEXT = """Loads the file."""
