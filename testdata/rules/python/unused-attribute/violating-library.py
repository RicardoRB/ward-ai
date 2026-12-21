class Config:
    pass


def configure(config):
    config.verbose = True
    Config().loud = True


class Holder:
    def __init__(self):
        self._settings = Config()
        self._settings.verbose = True
