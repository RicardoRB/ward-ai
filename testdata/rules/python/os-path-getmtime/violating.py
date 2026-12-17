import os
from os.path import getmtime as alias

a = os.path.getmtime('a')
b = alias('a')
