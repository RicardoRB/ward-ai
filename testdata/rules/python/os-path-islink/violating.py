import os
from os.path import islink as alias

a = os.path.islink('a')
b = alias('a')
