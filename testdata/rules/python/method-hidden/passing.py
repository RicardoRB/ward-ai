class A:
    def x(self):
        return 1

    y = 2


class Box:
    def __init__(self, size):
        self.size = size

    @property
    def size(self):
        return self._size

    @size.setter
    def size(self, value):
        self._size = value


class Meter:
    @property
    def reading(self):
        return self._reading

    @reading.setter
    def reading(self, value):
        self._reading = value

    @reading.deleter
    def reading(self):
        del self._reading


class Address(Base):
    @declared_attr
    def owner_id(cls):
        owner_id = Column(ForeignKey("owner.id"))
        return owner_id

    def link(cls_self, owner):
        cls_self.owner_cache = owner


def build():
    class Tagged(Base):
        @declared_attr
        def kind(cls):
            return Column(String)

    return Tagged


class Tagged(Base):
    kind = Column(String)
