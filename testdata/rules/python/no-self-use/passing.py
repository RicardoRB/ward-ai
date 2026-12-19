from library import Base


class Box:
    def label(self):
        return self.value

    @staticmethod
    def make():
        return 1

    def stub(self):
        pass

    def test_value(self):
        return 1

    def __repr__(self) -> str:
        """Show the box."""
        return "box"


class Derived(Base):
    def label(self):
        return "box"


# def label(self): return 1
TEXT = "def label(self): return 1"
