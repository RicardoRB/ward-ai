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
