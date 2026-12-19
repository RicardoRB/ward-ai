import io
from pathlib import Path

f = Path('data.txt').open()
buf = io.StringIO()

# io.open('data.txt')
_quoted = "io.open('data.txt')"
