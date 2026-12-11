import requests
from urllib.request import urlopen


async def fetch(url):
    first = requests.get(url)
    second = urlopen(url)
    return first, second
