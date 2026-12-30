from project.runner import register


# setup without __init__, read and reassigned by other methods
class Reader:
    def setup(self):
        self.rows = []

    def read(self):
        return len(self.rows)

    def clear(self):
        self.rows = None


# setup with an extra parameter
class Sized:
    def setup(self, size):
        self.size = size

    def grow(self):
        self.size = self.size + 1


# setup_method without its extra parameter
class Plain:
    def setup_method(self):
        self.value = 1

    def check(self):
        self.value = 2


# setup_method with its extra parameter
class Given:
    def setup_method(self, method):
        self.name = method

    def check(self):
        self.name = None


# setup_class on the class, with a helper called on it
class Shared:
    @classmethod
    def setup_class(cls):
        cls.pool = []
        setattr(cls, "size", 0)
        cls.connect()

    @classmethod
    def connect(cls):
        cls.link = object()

    def check(self):
        self.pool = None
        self.size = 1
        self.link = None


# the other class-level hook
class Cased:
    @classmethod
    def setUpClass(cls):
        cls.data = 1

    def check(self):
        self.data = 2


# setup_class that names its parameter self
class Older:
    def setup_class(self):
        self.count = 0

    def check(self):
        self.count = 1


# setup of a base that subclasses extend or keep
class Fixture:
    def setup(self):
        self.base = 1


class Extended(Fixture):
    def setup(self):
        super().setup()
        self.extra = 2

    def check(self):
        self.base = 3
        self.extra = 4


class Explicit(Fixture):
    def setup(self):
        Fixture.setup(self)

    def check(self):
        self.base = 5


class Kept(Fixture):
    def check(self):
        self.base = 6


# a helper reached from setup
class Staged:
    def setup(self):
        self.prepare()

    def prepare(self):
        self.stage = 1

    def check(self):
        self.stage = 2


# a helper reached from setup_method
class Seeded:
    def setup_method(self):
        self.seed()

    def seed(self):
        self.number = 4

    def check(self):
        self.number = 5


# setup_method that calls setup itself
class Chained:
    def setup_method(self):
        self.setup()

    def setup(self):
        self.ready = True

    def check(self):
        self.ready = False


# setup that sets names the file does not spell
class Unnamed:
    def setup(self, **values):
        for key, value in values.items():
            setattr(self, key, value)

    def check(self):
        self.anything = 1


# the same, in a helper that setup reaches
class Indirect:
    def setup(self):
        self.fill({})

    def fill(self, values):
        for key, value in values.items():
            setattr(self, key, value)

    def check(self):
        self.anything = 1


# setup called on a receiver of unknown type
class Unknown:
    def setup(self):
        self.state = 1

    def check(self):
        self.state = 2


def start(thing):
    thing.setup()


# the class passed as a value
class Registered:
    def setup(self):
        self.state = 1

    def check(self):
        self.state = 2


register(Registered)


# another class of the file is created
class Unrelated:
    pass


Unrelated()


# the same name created where it means something else
class Parser:
    def setup(self):
        self.tokens = []

    def check(self):
        self.tokens = None


def build():
    from project.parsing import Parser

    return Parser()


# setup_method defines although the class has __init__
class Mixed:
    def __init__(self):
        self.first = 1

    def setup_method(self):
        self.second = 2

    def check(self):
        self.second = 3


# setup_method reaches a helper that sets names the file does not spell
class Spread:
    def setup_method(self):
        self.spread({})

    def spread(self, values):
        self.__dict__.update(values)

    def check(self):
        self.anything = 1


# a name that is also bound to something else
class Shifted:
    def setup(self):
        self.state = 1

    def check(self):
        self.state = 2


def shift(job: Shifted):
    job = other()
    job.setup()


# the subclass's setup_method calls the setup of the base
class Ground:
    def setup(self):
        self.level = 1

    def check(self):
        self.level = 2


class Climber(Ground):
    def setup_method(self):
        self.setup()


# the subclass's __init__ calls the setup of the base
class Soil:
    def setup(self):
        self.depth = 1

    def check(self):
        self.depth = 2


class Digger(Soil):
    def __init__(self):
        self.setup()


# a helper of the base calls setup, and the subclass's setup_method calls the helper
class Frame:
    def setup(self):
        self.width = 1

    def arrange(self):
        self.setup()

    def check(self):
        self.width = 2


class Window(Frame):
    def setup_method(self):
        self.arrange()
