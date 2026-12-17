import os
from os import chmod as alias

a = os.chmod('a', 0o600)
b = alias('a', 0o600)
