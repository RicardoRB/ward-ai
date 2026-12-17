class Store:
    def save(self, a, b, c, d, e, f):
        return a


def keyword_only(a, b, c, d, e, *, f=1):
    return a


def worker(a, b, c, d, e, f):
    return a


run(worker)
