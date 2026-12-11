import os
from os.path import getctime as alias

a = os.path.getctime('a')
b = alias('a')
