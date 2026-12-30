def parse(value):
    return value


class Local:
    """Local."""

    @app.override
    def read(self):
        return 1
