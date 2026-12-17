from pathlib import Path


async def load(name):
    text = Path(name).read_text()
    if Path(name).exists():
        return text
    return Path("data").stat()
