import sys


def stop(text: str) -> None:
    print(text, file=sys.stderr)
    sys.exit(1)


def read(raw: bytes) -> str:
    try:
        text = raw.decode("utf-8")
    except UnicodeDecodeError:
        stop("bad")
    return text
