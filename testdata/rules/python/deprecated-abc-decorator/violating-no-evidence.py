class Base:
    @other.abstractproperty
    def size(self):
        ...

    @abstractproperty
    def name(self):
        ...
