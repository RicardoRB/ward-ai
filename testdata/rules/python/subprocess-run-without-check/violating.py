import subprocess
from subprocess import run as alias

a = subprocess.run(['ls'])
b = alias(['ls'])
