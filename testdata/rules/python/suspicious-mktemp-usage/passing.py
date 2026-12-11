import tempfile

fd, name = tempfile.mkstemp()
f = tempfile.NamedTemporaryFile()

# tempfile.mktemp()
_quoted = 'tempfile.mktemp()'
