d = {"a": 1}
for k in d:
    del d[k]


def clean(source):
    cache = dict(source)
    for key in cache:
        cache.pop(key)
