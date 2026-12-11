import subprocess
from subprocess import run as alias


async def first():
    a = subprocess.run(['ls'])


async def second():
    b = alias(['ls'])
