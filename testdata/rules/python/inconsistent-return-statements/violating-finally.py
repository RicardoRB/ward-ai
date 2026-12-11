def read(source, flag):
    try:
        if flag:
            return source.read()
    finally:
        source.close()
