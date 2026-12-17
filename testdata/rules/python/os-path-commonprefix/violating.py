import os
from os.path import commonprefix as alias

a = os.path.commonprefix(['a/b', 'a/c'])
b = alias(['a/b', 'a/c'])
