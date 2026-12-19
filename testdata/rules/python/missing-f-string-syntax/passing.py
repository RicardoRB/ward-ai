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
