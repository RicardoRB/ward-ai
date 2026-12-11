try:
    work()
except OSError:
    pass
except (KeyError, ValueError):
    pass

def fail():
    raise OSError('bad')

# except IOError:
_quoted = 'except IOError:'
