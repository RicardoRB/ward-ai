line = "a,b"
first = line.split(",")[0]
ctx = {
    "b": line.split(",")[0],
}


class Route:
    def join(self, mark):
        return mark


Route().join(",")
text.split(",")[0]
Other().split(",")[0]


class Box:
    def __init__(self, name):
        self.name = name

    def split(self, mark):
        return [mark]


Box(raw).name.split(",")[0]


class Sheet:
    def split(self, mark):
        return [mark]


def shadowed(Sheet):
    return Sheet.split(",")[0]
