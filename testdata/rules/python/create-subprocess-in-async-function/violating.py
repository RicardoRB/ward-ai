import subprocess
from subprocess import Popen as alias


async def first():
    a = subprocess.Popen(['ls'])


async def second():
    b = alias(['ls'])
