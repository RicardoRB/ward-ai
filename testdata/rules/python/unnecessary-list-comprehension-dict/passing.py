dict(items)
# dict([(k, v) for k, v in y])
_quoted = 'dict([(k, v) for k, v in y])'
# a conditional element names no key and value
dict([(k, v) if v else (v, k) for k, v in pairs])
dict([first if first else second for first, second in pairs])
