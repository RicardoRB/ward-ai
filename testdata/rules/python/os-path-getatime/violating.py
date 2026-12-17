import os
from os.path import getatime as alias

a = os.path.getatime('a')
b = alias('a')
