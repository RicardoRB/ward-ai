def read(path):
    handle = open(path)
    try:
        return handle.read()
    finally:
        handle.close()


try:
    run()
except ValueError:
    pass
note = "finally: pass"
# finally:
#     pass
