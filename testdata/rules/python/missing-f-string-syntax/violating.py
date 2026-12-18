def greet(name, day):
    print("Hello {name}! It is {day} today!")
    message = "Total {name!r:>10}"
    return message


class Greeter:
    def show(self, user):
        return "User {user.name} is {user.age}"


def nested(count):
    label = "items"

    def inner():
        return "There are {count} {label}"

    return inner
