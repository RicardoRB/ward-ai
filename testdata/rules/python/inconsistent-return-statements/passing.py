def f(flag):
    if flag:
        return 1
    return 2


def matching(flag):
    try:
        int(flag)
    except ValueError:
        return False
    else:
        return True


def guarded(user):
    if user:
        return user.name
    abort(403)


import argparse
from typing import Never, NoReturn


def fail() -> NoReturn:
    raise ValueError("x")


def parsed(flag):
    parser = argparse.ArgumentParser()
    if flag:
        return 1
    parser.error("x")


def declared(flag):
    if flag:
        return 1
    fail()


class Box:
    def abandon(self) -> "Never":
        raise ValueError("x")

    def run(self, flag):
        if flag:
            return 1
        self.abandon()


def through(flag, box):
    if flag:
        return 1
    Box.abandon(box)


from typing import assert_never


def exhausted(flag: bool):
    if flag is True:
        return 1
    if flag is False:
        return 2
    assert_never(flag)


class Tool:
    def __init__(self):
        self.parser = argparse.ArgumentParser()

    def run(self, flag):
        if flag:
            return 1
        self.parser.error("x")


def typed(flag):
    parser: argparse.ArgumentParser = argparse.ArgumentParser()
    if flag:
        return 1
    parser.error("x")


class Failing:
    def fail(self) -> NoReturn:
        raise ValueError("x")


class Inheriting(Failing):
    def run(self, flag):
        if flag:
            return 1
        self.fail()
