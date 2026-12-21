from functools import lru_cache

import click


@lru_cache(maxsize=None)
def cached(a, b):
    return a + b


def plain(a, b):
    return a


@click.command()
def command(name):
    return name


cached(1)
plain(1)
command()
