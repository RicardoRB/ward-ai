class Base:
    def __init__(self):
        self.phase = 0


class Middle(Base):
    def advance(self):
        self.phase = 1
        self.stage = 2


class Alone(Missing):
    def run(self):
        self.mark = 1
