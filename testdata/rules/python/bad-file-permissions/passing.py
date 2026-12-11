import os

os.chmod('/tmp/data', 0o750)
os.chmod(path, 0o644)
os.chmod(path, mode)

# os.chmod(path, 0o777)
_quoted = 'os.chmod(path, 0o777)'
