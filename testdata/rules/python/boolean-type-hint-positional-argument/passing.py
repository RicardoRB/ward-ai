def configure(name, *, enabled: bool):
    pass


def other(count: int, text: str, flag: "bool | None" = None):
    pass


class Client:
    def __init__(self, secure: bool):
        pass


def on_flag(ctx, param, value: bool):
    return value


def on_event(sender, enabled: bool):
    return enabled


option(callback=on_flag)
signal.connect(on_event)
