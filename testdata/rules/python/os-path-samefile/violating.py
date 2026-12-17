import os
from os.path import samefile as alias

a = os.path.samefile('a', 'b')
b = alias('a', 'b')
