def parse(value):
    """Parse a value."""
    return value


def _helper(value):
    return value
# def parse(value):
_quoted = 'def parse(value):'


from typing_extensions import override


class Reader(Base):
    """Reads."""

    @override
    def read(self):
        return 1
