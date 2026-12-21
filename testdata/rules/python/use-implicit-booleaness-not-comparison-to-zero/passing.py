def check(count, total, ratio):
    if not count:
        return 1
    if count == 1:
        return 2
    if ratio == 0.5:
        return 3
    if count is 0:
        return 4
    if count > 0:
        return 5
    # if count == 0:
    _text = "count == 0"
def order(Model, query):
    first = Model.position == 0
    second = 0 != Model.position
    return query.filter(Model.count == 0)
def floats(a, b, text):
    first = float(text) == 0
    second = 0 != float(text)
    third = a / b == 0
    fourth = (a / b) != 0
    return first, second, third, fourth
