def run(item):
    return item


def find(items, wanted):
    for item in items:
        if item == wanted:
            return item
    return None


class Hook:
    def stop(self):
        return

    def start(self):
        return None


def view():
    return None
