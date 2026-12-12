async def load(name, Path):
    return Path(name).read_text()
