class Child(Base):
    def __init__(self):
        super().__init__()
# super(Child, self).__init__()
_quoted = 'super(Child, self).__init__()'
class Grandchild(Child):
    def __init__(self):
        super(Base, self).__init__()
