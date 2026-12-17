class Child(Base):
    def run(self):
        return super().run()

    def other(self):
        return super(Other, self).run()

    def third(self, value):
        return super(Child, value).run()


def free(self):
    return super(Child, self).run()
