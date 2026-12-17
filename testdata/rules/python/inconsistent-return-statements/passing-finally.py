def read(source):
    try:
        return source.read()
    finally:
        source.close()


def spin(queue):
    try:
        while True:
            item = queue.get()
            if item:
                return item
    finally:
        queue.close()


def nested(source):
    try:
        try:
            data = source.read()
        except ValueError:
            raise
        return data
    finally:
        source.close()
