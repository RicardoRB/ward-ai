def save(path, data):
    with open(path, "w") as handle:
        handle.write(data)


def save_again(path):
    with open(path, "wb") as out:
        out.write(b"data")
