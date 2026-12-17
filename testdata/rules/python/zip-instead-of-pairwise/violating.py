def gaps(values, self):
    first = zip(values, values[1:])
    second = zip(self.items, self.items[1:])
    return first, second
