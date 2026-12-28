try:
    pass
except ValueError:
    raise

import sys
import sys as system
from sys import exc_info


def direct(e):
    if sys.exc_info()[1] is e:
        raise


def aliased():
    if system.exc_info()[0] is not None:
        raise


def imported(flag):
    if flag and exc_info()[1]:
        raise


def local(e):
    info = sys.exc_info()
    if info[1] is e:
        raise


def unpacked(e):
    kind, value, trace = sys.exc_info()
    if value is e:
        raise


def current():
    if sys.exception() is not None:
        raise


def second(flag):
    if flag:
        pass
    elif isinstance(sys.exc_info()[1], OSError):
        cleanup()
        raise


def otherwise():
    if sys.exc_info()[0] is None:
        pass
    else:
        raise
