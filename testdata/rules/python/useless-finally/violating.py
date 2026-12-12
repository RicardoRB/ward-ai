def read(path):
    try:
        return open(path).read()
    finally:
        pass


try:
    run()
except ValueError:
    handle()
finally:
    pass
