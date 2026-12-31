class Thing:
    def __custom__(self):
        pass

    def __foo_bar__(self):
        pass


class Other(Base):
    @property
    def __adapt__(self):
        return 1
