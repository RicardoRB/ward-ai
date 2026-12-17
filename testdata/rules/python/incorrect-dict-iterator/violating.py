def run(mapping):
    for key, _ in mapping.items():
        print(key)
    for _, value in mapping.items():
        print(value)
    for key, _unused in self.table.items():
        print(key)
