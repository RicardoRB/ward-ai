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
