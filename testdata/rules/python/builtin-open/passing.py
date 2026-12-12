import io
from pathlib import Path


def open(path):
    return path


with Path("data.txt").open() as handle:
    text = handle.read()
other = io.open("data.txt")
