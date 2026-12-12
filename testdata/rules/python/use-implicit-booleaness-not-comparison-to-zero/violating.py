def check(count, total):
    if count == 0:
        return 1
    if 0 != total:
        return 2
def last(query):
    return Model.query.count() == 0
