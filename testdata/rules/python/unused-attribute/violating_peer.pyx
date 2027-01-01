# parser.port and parser.debug are read here by no code.
from violating cimport Config

NOTE = "config.port config.debug"


def configure(config):
    config.port = 1
    config.debug += 1
