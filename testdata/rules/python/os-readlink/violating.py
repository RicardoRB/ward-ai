import os
from os import readlink as alias

a = os.readlink('a')
b = alias('a')
