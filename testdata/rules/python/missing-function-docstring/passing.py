def run():
    """Run."""
    return 1


def _hidden() -> int:
    return 2


class Base:
    """Base."""

    def clean(self):
        """Validate."""


class Child(Base):
    """Child."""

    def clean(self):
        return super().clean()


def outer():
    """Run it."""

    def helper(x):
        return x

    return helper(1)
