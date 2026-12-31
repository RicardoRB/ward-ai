def f(flag):
    if flag:
        return 1


def partial(flag):
    try:
        int(flag)
    except ValueError:
        return False


def reporting(flag, logger):
    if flag:
        return 1
    logger.error("x")


class Other:
    def abandon(self) -> NoReturn:
        raise ValueError("x")


class Unrelated:
    def run(self, flag):
        if flag:
            return 1
        self.abandon()


def assert_never(value):
    return value


def own_name(flag):
    if flag:
        return 1
    assert_never(flag)


def build():
    parser = argparse.ArgumentParser()
    return parser


def given(parser, flag):
    if flag:
        return 1
    parser.error("x")


def stop():
    return None


def outer():
    def stop() -> NoReturn:
        raise ValueError("x")

    stop()


def module_stop(flag):
    if flag:
        return 1
    stop()


def other_parser(value, registry):
    run = registry.add_parser("run")
    if value:
        return value
    run.error("no value")


class Swapped:
    def __init__(self):
        self.parser = argparse.ArgumentParser()

    def swap(self, pair):
        self.parser, self.other = pair

    def run(self, flag):
        if flag:
            return 1
        self.parser.error("x")
