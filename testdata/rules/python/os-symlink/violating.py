import os
from os import symlink as alias

a = os.symlink('a', 'b')
b = alias('a', 'b')
