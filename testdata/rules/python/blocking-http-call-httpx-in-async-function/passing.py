import httpx


def fetch(url):
    return httpx.get(url)


async def other(url):
    async with httpx.AsyncClient() as client:
        return await client.get(url)
