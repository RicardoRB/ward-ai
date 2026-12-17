import markupsafe
from markupsafe import Markup


def render():
    first = Markup("<b>fixed</b>")
    second = markupsafe.Markup("<i>fixed</i>")
    return first, second


# Markup(user)
TEXT = "Markup(user)"


def fixed_text():
    text = "<p>fixed</p>"

    def inner():
        return Markup(text)

    return inner
