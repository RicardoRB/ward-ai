from helpers import *

requests.get(url, timeout=5)


def worker(requests, url):
    return requests.get(url)


def other_attributes(self):
    return self.requests.get(url)


requests.get(url)
