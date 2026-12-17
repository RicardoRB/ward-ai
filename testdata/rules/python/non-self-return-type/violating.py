class Builder:
    def __enter__(self) -> "Builder":
        return self

    def __iadd__(self, other) -> Builder:
        return self
