def configure(name, enabled: bool):
    pass


class Client:
    def connect(self, secure: bool = False):
        pass


def toggle(name, enabled: bool):
    return enabled


run(toggle)
