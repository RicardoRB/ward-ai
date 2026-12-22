class A:
    def x(self):
        return 1

    x = 2


class Reading(Base):
    @declared_attr
    def level(cls):
        return Column(Integer)

    level = Column(Integer)

    def reset(self):
        self.level = 0


class Plain:
    @logged
    def total(self):
        return 0

    def reset(self):
        self.other, self.total = 0, 1
