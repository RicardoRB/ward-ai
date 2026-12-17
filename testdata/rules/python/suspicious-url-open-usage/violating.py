import urllib.request
from urllib.request import urlopen


def fetch(address, other):
    first = urllib.request.urlopen(address)
    second = urlopen(other, timeout=3)
    return first, second


def build(base):
    return urlopen(f"{base}/health")
