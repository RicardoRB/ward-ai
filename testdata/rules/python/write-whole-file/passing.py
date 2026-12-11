def save(path, data, more):
    with open(path, "w") as handle:
        handle.write(data)
        handle.write(more)
    with open(path, "w") as handle:
        print(data, file=handle)
    with opener(path) as handle:
        handle.write(data)
    with open(path, "w") as handle, open(path) as other:
        handle.write(data)


text = "with open(path) as handle: handle.write(data)"
# with open(path) as handle: handle.write(data)
