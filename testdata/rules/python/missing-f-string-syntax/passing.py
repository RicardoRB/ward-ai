import logging

logger = logging.getLogger(__name__)


def greet(name, day):
    """Greets {name} on {day}."""
    print(f"Hello {name}! It is {day} today!")
    print("Hello {name}!".format(name=name))
    print("Hello {unknown}!")
    print("Hello {}! {0}")
    print("Escaped {{name}}")
    print("Spaced { name }")
    print("A {name!r" )
    logger.info("Hello {name}")
    translate("Hello {name}", name=name)
    template = "Hello {name}"
    return template.format(name=name)


def translate(text, **values):
    return text.format(**values)


def other(items):
    value = "{items}" "{more}"
    return {"a": items}


def fill_by_replace(title, body):
    page = "<h1>{title}</h1><p>{body}</p>"
    page = page.replace("{title}", title)
    return page.replace("{body}", body)


def fill_in_one_call(title):
    return "<h1>{title}</h1>".replace("{title}", title)


def fill_with_a_placeholder_argument(title):
    template = open("page.html").read()
    return template.replace("{title}", title)


def fill_by_format(title, body):
    page = "<h1>{title}</h1><p>{body}</p>"
    return page.format(title=title, body=body)


def pattern(name):
    values = ["{name!}", "{name!x}"]
    return values, name
