class Sized:
    def __len__(self, extra):
        return 0

    def __getitem__(self, key, other):
        return key

    def __eq__(self):
        return True

    def __exit__(self, kind, value, trace, more):
        return None
