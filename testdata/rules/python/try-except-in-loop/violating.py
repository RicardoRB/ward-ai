def stop_at_first(items):
    for item in items:
        try:
            use(item)
        except ValueError:
            break
    for item in items:
        try:
            use(item)
        except ValueError as error:
            log(error)
            raise
        except KeyError:
            return None
    while items:
        try:
            use(items.pop())
        except ValueError:
            if items:
                return False
            else:
                raise
    for item in items:
        try:
            use(item)
        except:
            with lock:
                return item
