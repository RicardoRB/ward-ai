def run(mapping):
    for key, value in mapping.items():
        print(key, value)
    for key in mapping.keys():
        print(key)
    for key, _ in mapping.other():
        print(key)
    text = "for key, _ in mapping.items():"
    # for key, _ in mapping.items():
    return text
