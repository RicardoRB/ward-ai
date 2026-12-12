from pathlib import Path


def load(name):
    return Path(name).read_text()


async def build(name):
    path = Path(name)
    return path.parent, Path(name).name, Path(name).suffix


async def describe():
    note = "Path(name).read_text()"
    # Path(name).read_text()
    return note
