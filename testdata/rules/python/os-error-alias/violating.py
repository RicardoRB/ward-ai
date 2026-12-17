try:
    work()
except IOError:
    pass

def fail():
    raise EnvironmentError('bad')
