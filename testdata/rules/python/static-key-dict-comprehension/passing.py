d = {"a": 1}
e = {k: v for k, v in z}
f = {"items": [v for v in y]}

units = {"%s%s" % ("pre", k): v**2 for k, v in {"a": 1}.items()}
# d2 = {"a": v for v in y}
_quoted = 'd2 = {"a": v for v in y}'

name = "n"
stats = {f"mean_{name}": v for name, v in rows}
by_percent = {"%s" % name: v for name, v in rows}
by_method = {name.upper(): v for name, v in rows}
by_tuple = {(name, 1): v for name, v in rows}
by_format = {"{}".format(name): v for name, v in rows}
by_raw_f = {rf"{name}x": v for name, v in rows}
# stats = {f"mean_{name}": v for name, v in rows}
_text = 'stats = {f"mean_{name}": v for name, v in rows}'
