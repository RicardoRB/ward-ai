class Base:
    def run(self, value=1):
        return value


class Child(Base):
    def run(self, value=2):
        return value


class Loader:
    def __init__(self, path, strict=False):
        self.path = path

    def __new__(cls, path, strict=False):
        return object.__new__(cls)

    def __init_subclass__(cls, flag=True):
        pass


class FileLoader(Loader):
    def __init__(self, path, strict):
        self.path = path

    def __new__(cls, path, strict):
        return object.__new__(cls)

    def __init_subclass__(cls, flag):
        pass
