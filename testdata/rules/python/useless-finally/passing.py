def read(path):
    handle = open(path)
    try:
        return handle.read()
    finally:
        handle.close()


try:
    run()
except ValueError:
    print("failed")
note = "finally: pass"
# finally:
#     pass
