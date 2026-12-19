def one():
    value = compute()
    return value + 1


def two():
    value = compute()
    log(value)
    return value


def three():
    value = other = compute()
    return value, other


def four(self):
    self.value = compute()
    return self.value


def five():
    value: int = compute()
    return value


def six():
    text = "value = compute(); return value"
    # value = compute(); return value
    return text.strip()
