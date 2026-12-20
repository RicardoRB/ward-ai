for x in x:
    print(x)


def nested(path):
    for path in sorted(path.glob("*.md")):
        print(path)
