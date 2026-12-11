import logging
from logging import warn as alias

a = logging.warn('careful')
b = alias('careful')
