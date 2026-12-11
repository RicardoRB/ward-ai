d = {"a": 1}
e = {k: v for k, v in z}
f = {"items": [v for v in y]}

units = {"%s%s" % ("pre", k): v**2 for k, v in {"a": 1}.items()}
# d2 = {"a": v for v in y}
_quoted = 'd2 = {"a": v for v in y}'
