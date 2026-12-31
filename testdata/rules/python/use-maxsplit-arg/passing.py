line = "a,b"
first = line.split(",", 1)[0]
ctx = {
    "a": 1,
    "b": line.split(",", 1)[0],
}
# first = line.split(",")[0]
_quoted = 'first = line.split(",")[0]'


class Route:
    def split(self, mark):
        return [self, mark]


Route().split(",")[0]
