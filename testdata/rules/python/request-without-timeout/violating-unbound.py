from helpers import *


def run(url):
    return requests.get(url)


async def run_async(url):
    return await requests.post(url, json={})


def after_an_attribute_write():
    requests.counter = 1
    return requests.delete(url).status_code
