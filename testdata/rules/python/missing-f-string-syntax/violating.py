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


def forgotten_prefix(title, body):
    return "<h1>{title}</h1><p>{body}</p>"  # <-


def replaced_another_name(title):
    page = "<h1>{title}</h1>"  # <-
    return page.replace("{heading}", "x")


def shown(name):
    text = "{name!r}"
    return text
