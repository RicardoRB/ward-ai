def fetch(config, quiet):
    if quiet:
        return run(config, stdout=None)
    return run(config)


fetch(cfg, True)


def render(item, compact=False):
    return "short" if compact else "long"


render(item, compact=True)


def save(record, validate=True):
    if not validate:
        return record
    return check(record)


save(record, False)


def pick(value, strict):
    if value is None:
        return 0
    elif strict:
        return 1
    return 2


pick(1, strict=False)


class Store:
    def write(self, record, force):
        if force:
            self.overwrite(record)
        else:
            self.append(record)

    def update(self, record):
        self.write(record, True)

    @staticmethod
    def make(name, shared):
        return Shared(name) if shared else Local(name)

    @classmethod
    def create(cls, name, shared):
        if shared:
            return cls(name)
        return None


Store.make("a", True)
Store.create("b", shared=False)


def label_only(config, quiet):
    if quiet:
        return call(quiet=1)
    return 2


label_only(cfg, True)
