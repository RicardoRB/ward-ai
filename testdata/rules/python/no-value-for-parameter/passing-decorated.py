import click
from click import command as make_command
from functools import lru_cache
from unittest import mock
from werkzeug import utils as helpers
import typer

app = typer.Typer()


@click.command()
@click.option("--name")
def main(name):
    print(name)


@click.group()
def cli():
    pass


@cli.command()
@click.argument("path")
def build(path):
    print(path)


@cli.group()
def nested():
    pass


@nested.command()
def leaf(value):
    print(value)


@make_command()
def renamed(name):
    print(name)


@app.command()
def hello(who):
    print(who)


@mock.patch("os.getcwd")
def patched(getcwd, name):
    return getcwd


@helpers.wrap_around
def wrapped(first, second):
    return first


if __name__ == "__main__":
    main()
    cli()
    build()
    nested()
    leaf()
    renamed()
    hello()
    patched("x")
    wrapped()
