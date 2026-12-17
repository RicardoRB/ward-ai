def strip(name):
    if name.startswith("pre_"):
        name = name[len("pre_"):]
    return name


def strip_attr(self, prefix):
    if self.value.startswith(prefix):
        self.value = self.value[len(prefix):]
