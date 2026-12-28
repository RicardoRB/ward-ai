try:
    pass
except ValueError:
    raise
raise

import sys
from mylib import exc_info


def absent():
    if sys.exc_info()[0] is None:
        raise


def negated():
    if not sys.exc_info()[1]:
        raise


def either(flag):
    if flag or sys.exc_info()[1]:
        raise


def not_the_system_one():
    if exc_info()[1]:
        raise


def other_branch():
    if sys.exc_info()[1] is not None:
        pass
    else:
        raise


def after(flag):
    if sys.exc_info()[1]:
        log()
    raise


def held(flag):
    error = sys.exc_info()[1]
    error = flag
    if error:
        raise


def later():
    if sys.exc_info()[1]:
        def again():
            raise
