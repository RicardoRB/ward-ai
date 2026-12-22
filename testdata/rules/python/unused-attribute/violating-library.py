class Config:
    pass


def configure(config):
    config.verbose = True
    Config().loud = True


class Holder:
    def __init__(self):
        self._settings = Config()
        self._settings.verbose = True


class Quoted:
    def __init__(self, settings: "Config", other: 'Optional["Config"]'):
        self._quoted = settings
        self._quoted.verbose = True
        self._other = other
        self._other.verbose = True
