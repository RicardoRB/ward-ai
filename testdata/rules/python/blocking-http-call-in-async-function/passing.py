import requests
import aiohttp


def fetch(url):
    return requests.get(url)


async def other(url, session):
    return await session.get(url)
