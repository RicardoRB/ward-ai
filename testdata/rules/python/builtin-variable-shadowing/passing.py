items = [1, 2]
identifier = 5
print(items)
obj.id = 3
mapping["list"] = 1
for list in []:
    pass


def build(values):
    result = list(values)
    return result


class Settings:
    id = 7
    help = "a class attribute that the methods reach through self"
    format: str = "json"

    def show(self):
        return self.id
