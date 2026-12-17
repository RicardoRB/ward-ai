import time
from time import sleep as nap


async def first():
    time.sleep(1)


async def second():
    nap(2)
