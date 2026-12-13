import urllib.request
from urllib.request import urlopen


def fetch():
    first = urllib.request.urlopen("https://example.org/a")
    second = urlopen("http://example.org/b", timeout=3)
    return first, second


def open_later(thing):
    return thing.urlopen


# urllib.request.urlopen(address)
TEXT = "urllib.request.urlopen(address)"


def probe(port):
    with urlopen(f"http://127.0.0.1:{port}/health") as response:
        return response.status
