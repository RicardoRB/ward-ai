ok = name.startswith(('a', 'b'))
other = name.startswith('a') or other.startswith('b')
mix = name.startswith('a') or name.endswith('b')
both = name.startswith('a') and name.startswith('b')

# name.startswith('a') or name.startswith('b')
_quoted = "name.startswith('a') or name.startswith('b')"
