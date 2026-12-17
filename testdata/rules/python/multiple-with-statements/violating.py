def copy(a, b):
    with open(a) as source:
        with open(b, "w") as target:
            target.write(source.read())
